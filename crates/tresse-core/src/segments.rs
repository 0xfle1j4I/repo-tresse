//! Segments d'un téléchargement et plan qui les assemble.

use crate::{ByteCount, ByteRange, ConnectionCount, CoreError};

/// Segment : une plage du fichier et les octets déjà écrits depuis son début.
///
/// Invariant : `downloaded <= range.byte_count()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Segment {
    range: ByteRange,
    downloaded: ByteCount,
}

impl Segment {
    /// Segment neuf, rien d'écrit.
    pub const fn new(range: ByteRange) -> Self {
        Self {
            range,
            downloaded: ByteCount::ZERO,
        }
    }

    /// Segment déjà avancé (relu depuis la base) ; refuse une progression plus grande que la plage.
    pub fn with_downloaded(range: ByteRange, downloaded: ByteCount) -> Result<Self, CoreError> {
        if downloaded > range.byte_count() {
            return Err(CoreError::SegmentOverflow);
        }
        Ok(Self { range, downloaded })
    }

    /// Plage couverte.
    pub const fn range(self) -> ByteRange {
        self.range
    }

    /// Octets écrits depuis le début de la plage.
    pub const fn downloaded(self) -> ByteCount {
        self.downloaded
    }

    /// Position du prochain octet à écrire (après la fin quand le segment est complet).
    pub const fn position(self) -> u64 {
        // Ne déborde pas : downloaded <= taille, et la plage finit avant u64::MAX.
        self.range.start() + self.downloaded.get()
    }

    /// Octets qui restent à écrire.
    pub fn remaining(self) -> ByteCount {
        // Jamais négatif d'après l'invariant.
        self.range
            .byte_count()
            .checked_sub(self.downloaded)
            .unwrap_or_default()
    }

    /// Vrai quand toute la plage est écrite.
    pub fn is_complete(self) -> bool {
        self.downloaded == self.range.byte_count()
    }

    /// Ajoute des octets écrits ; refuse de dépasser la fin de la plage (le segment reste alors
    /// inchangé).
    pub fn record(&mut self, written: ByteCount) -> Result<(), CoreError> {
        let downloaded = self
            .downloaded
            .checked_add(written)
            .filter(|total| *total <= self.range.byte_count())
            .ok_or(CoreError::SegmentOverflow)?;
        self.downloaded = downloaded;
        Ok(())
    }
}

/// Le serveur accepte-t-il les requêtes de plage (`206 Partial Content`) ?
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RangeSupport {
    /// Plages acceptées : plusieurs connexions possibles.
    Supported,
    /// Plages refusées : une seule connexion, une reprise repart du début.
    Unsupported,
}

/// Plan de segments : partition exacte de `[0, total)`, dans l'ordre, sans trou ni chevauchement.
///
/// Un fichier vide n'a aucun segment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SegmentPlan {
    total: ByteCount,
    segments: Vec<Segment>,
}

impl SegmentPlan {
    /// Nombre maximal de segments (le découpage dynamique en crée au fil du téléchargement ; cette
    /// borne protège la lecture d'une base abîmée).
    pub const MAX_SEGMENTS: usize = 4096;
    /// Taille minimale d'un segment au découpage de départ (IDM-REA : 1 Mio).
    pub const MIN_SEGMENT_SIZE: u64 = 1024 * 1024;
    /// Taille minimale de la moitié cédée par un découpage dynamique (IDM-REA : 512 Kio).
    pub const MIN_SPLIT_SIZE: u64 = 512 * 1024;

    /// Plan de départ, comme IDM-REA : sans plages, un seul segment ; sinon un segment par tranche
    /// de 1 Mio, au plus un par connexion, le dernier prenant le reste. Un fichier vide n'a aucun
    /// segment.
    pub fn initial(
        total: ByteCount,
        connections: ConnectionCount,
        ranges: RangeSupport,
    ) -> Result<Self, CoreError> {
        let bytes = total.get();
        if bytes == 0 {
            return Self::new(total, Vec::new());
        }
        let count = match ranges {
            RangeSupport::Unsupported => 1,
            RangeSupport::Supported => {
                (bytes / Self::MIN_SEGMENT_SIZE).clamp(1, u64::from(connections.get()))
            }
        };
        // count <= bytes : chaque tranche fait au moins un octet, sans débordement.
        let chunk = bytes / count;
        let segments = (0..count)
            .map(|i| {
                let start = i * chunk;
                let end = if i + 1 == count {
                    bytes - 1
                } else {
                    start + chunk - 1
                };
                ByteRange::new(start, end).map(Segment::new)
            })
            .collect::<Result<Vec<_>, _>>()?;
        Self::new(total, segments)
    }

    /// Vérifie que `segments`, dans l'ordre, couvrent exactement `[0, total)`.
    pub fn new(total: ByteCount, segments: Vec<Segment>) -> Result<Self, CoreError> {
        if segments.len() > Self::MAX_SEGMENTS {
            return Err(CoreError::PlanTooManySegments {
                count: segments.len(),
                max: Self::MAX_SEGMENTS,
            });
        }
        let mut next = 0_u64;
        for segment in &segments {
            let range = segment.range();
            if range.start() != next {
                return Err(CoreError::PlanNotPartition);
            }
            // Ne déborde pas : une plage finit avant u64::MAX.
            next = range.end_inclusive() + 1;
        }
        if next != total.get() {
            return Err(CoreError::PlanNotPartition);
        }
        Ok(Self { total, segments })
    }

    /// Taille du fichier.
    pub const fn total(&self) -> ByteCount {
        self.total
    }

    /// Segments, dans l'ordre du fichier.
    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// Octets écrits, tous segments confondus (au plus `total`, sans débordement possible).
    pub fn downloaded(&self) -> ByteCount {
        self.segments.iter().fold(ByteCount::ZERO, |sum, segment| {
            sum.checked_add(segment.downloaded()).unwrap_or(sum)
        })
    }

    /// Vrai quand tous les segments sont complets (toujours vrai pour un fichier vide).
    pub fn is_complete(&self) -> bool {
        self.segments.iter().all(|segment| segment.is_complete())
    }

    /// Ajoute des octets écrits au segment `index`.
    pub fn record(&mut self, index: usize, written: ByteCount) -> Result<(), CoreError> {
        self.segments
            .get_mut(index)
            .ok_or(CoreError::SegmentIndexOutOfRange)?
            .record(written)
    }

    /// Parmi les segments que `eligible` désigne (ceux en cours de transfert, pour le moteur), le
    /// premier au plus grand reste, s'il peut être coupé (reste d'au moins deux fois
    /// [`SegmentPlan::MIN_SPLIT_SIZE`]).
    pub fn largest_splittable(&self, eligible: impl Fn(usize) -> bool) -> Option<usize> {
        let mut best: Option<(usize, ByteCount)> = None;
        for (index, segment) in self.segments.iter().enumerate() {
            let remaining = segment.remaining();
            let splittable = remaining.get() >= 2 * Self::MIN_SPLIT_SIZE;
            if splittable && eligible(index) && best.is_none_or(|(_, top)| remaining > top) {
                best = Some((index, remaining));
            }
        }
        best.map(|(index, _)| index)
    }

    /// Coupe le segment `index` à la position `at` : il garde `[début, at - 1]`, un nouveau segment
    /// `[at, fin]` est inséré juste après. `at` doit suivre tout ce qui est déjà écrit (le moteur
    /// passe la position réellement reçue, qui est en avance sur la progression synchronisée).
    pub fn split_at(&mut self, index: usize, at: u64) -> Result<usize, CoreError> {
        if self.segments.len() >= Self::MAX_SEGMENTS {
            return Err(CoreError::PlanTooManySegments {
                count: self.segments.len() + 1,
                max: Self::MAX_SEGMENTS,
            });
        }
        let slot = self
            .segments
            .get_mut(index)
            .ok_or(CoreError::SegmentIndexOutOfRange)?;
        let end = slot.range().end_inclusive();
        if at <= slot.position() || at > end {
            return Err(CoreError::SegmentTooSmallToSplit);
        }
        let kept = Segment::with_downloaded(
            ByteRange::new(slot.range().start(), at - 1)?,
            slot.downloaded(),
        )?;
        let given = Segment::new(ByteRange::new(at, end)?);
        *slot = kept;
        self.segments.insert(index + 1, given);
        Ok(index + 1)
    }

    /// Indice du segment qui commence à `start` (le début d'un segment ne change jamais).
    pub fn index_of(&self, start: u64) -> Option<usize> {
        self.segments
            .binary_search_by_key(&start, |segment| segment.range().start())
            .ok()
    }

    /// Découpage dynamique (ENG-06) : le segment `index` garde la première moitié de son reste, un
    /// nouveau segment, inséré juste après, prend la seconde pour une connexion libre. Aucun octet
    /// écrit n'est perdu. Renvoie l'indice du nouveau segment.
    pub fn split(&mut self, index: usize) -> Result<usize, CoreError> {
        if self.segments.len() >= Self::MAX_SEGMENTS {
            return Err(CoreError::PlanTooManySegments {
                count: self.segments.len() + 1,
                max: Self::MAX_SEGMENTS,
            });
        }
        let slot = self
            .segments
            .get_mut(index)
            .ok_or(CoreError::SegmentIndexOutOfRange)?;
        let remaining = slot.remaining().get();
        if remaining < 2 * Self::MIN_SPLIT_SIZE {
            return Err(CoreError::SegmentTooSmallToSplit);
        }
        // middle > position : la moitié gardée contient tout ce qui est déjà écrit.
        let middle = slot.position() + remaining / 2;
        let end = slot.range().end_inclusive();
        let kept = Segment::with_downloaded(
            ByteRange::new(slot.range().start(), middle - 1)?,
            slot.downloaded(),
        )?;
        let given = Segment::new(ByteRange::new(middle, end)?);
        *slot = kept;
        self.segments.insert(index + 1, given);
        Ok(index + 1)
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::{RangeSupport, Segment, SegmentPlan};
    use crate::{ByteCount, ByteRange, ConnectionCount, CoreError};

    const MIB: u64 = 1024 * 1024;

    fn connections(n: u8) -> ConnectionCount {
        ConnectionCount::new(n).unwrap()
    }

    #[test]
    fn the_initial_plan_follows_idm_rea() {
        let empty =
            SegmentPlan::initial(ByteCount::ZERO, connections(8), RangeSupport::Supported).unwrap();
        assert_eq!(empty.segments(), &[]);

        let single = SegmentPlan::initial(
            ByteCount::new(10 * MIB),
            connections(8),
            RangeSupport::Unsupported,
        )
        .unwrap();
        assert_eq!(single.segments().len(), 1);

        let small =
            SegmentPlan::initial(ByteCount::new(100), connections(8), RangeSupport::Supported)
                .unwrap();
        assert_eq!(small.segments().len(), 1);

        // 10 Mio, 8 connexions : 8 segments (10 tranches de 1 Mio, plafonnées par les connexions).
        let plan = SegmentPlan::initial(
            ByteCount::new(10 * MIB),
            connections(8),
            RangeSupport::Supported,
        )
        .unwrap();
        assert_eq!(plan.segments().len(), 8);
        assert_eq!(plan.segments()[0].range().byte_count().get(), 10 * MIB / 8);

        // 3,5 Mio : 3 segments, le dernier prend le reste.
        let total = 3 * MIB + MIB / 2;
        let plan = SegmentPlan::initial(
            ByteCount::new(total),
            connections(8),
            RangeSupport::Supported,
        )
        .unwrap();
        assert_eq!(plan.segments().len(), 3);
        assert_eq!(plan.segments()[2].range().end_inclusive(), total - 1);
    }

    #[test]
    fn eng_06_free_connection_takes_over_half_of_a_slow_segment() {
        let range = ByteRange::new(0, 10 * MIB - 1).unwrap();
        let slow = Segment::with_downloaded(range, ByteCount::new(2 * MIB)).unwrap();
        let mut plan = SegmentPlan::new(ByteCount::new(10 * MIB), vec![slow]).unwrap();
        assert_eq!(plan.largest_splittable(|_| true), Some(0));
        let given = plan.split(0).unwrap();
        assert_eq!(given, 1);
        let segments = plan.segments();
        // Reste de 8 Mio coupé en deux : 2 Mio écrits + 4 Mio gardés, 4 Mio cédés.
        assert_eq!(segments[0].range(), ByteRange::new(0, 6 * MIB - 1).unwrap());
        assert_eq!(segments[0].downloaded(), ByteCount::new(2 * MIB));
        assert_eq!(
            segments[1].range(),
            ByteRange::new(6 * MIB, 10 * MIB - 1).unwrap()
        );
        assert_eq!(segments[1].downloaded(), ByteCount::ZERO);
        assert_eq!(plan.downloaded(), ByteCount::new(2 * MIB));
    }

    #[test]
    fn split_at_never_cuts_before_what_is_written() {
        let range = ByteRange::new(0, 99).unwrap();
        let written = Segment::with_downloaded(range, ByteCount::new(40)).unwrap();
        let mut plan = SegmentPlan::new(ByteCount::new(100), vec![written]).unwrap();
        assert_eq!(plan.split_at(0, 40), Err(CoreError::SegmentTooSmallToSplit));
        assert_eq!(
            plan.split_at(0, 100),
            Err(CoreError::SegmentTooSmallToSplit)
        );
        assert_eq!(plan.split_at(0, 70), Ok(1));
        assert_eq!(plan.segments()[0].range(), ByteRange::new(0, 69).unwrap());
        assert_eq!(plan.segments()[0].downloaded(), ByteCount::new(40));
        assert_eq!(plan.segments()[1].range(), ByteRange::new(70, 99).unwrap());
        assert_eq!(plan.index_of(70), Some(1));
        assert_eq!(plan.index_of(71), None);
        assert_eq!(plan.downloaded(), ByteCount::new(40));
    }

    #[test]
    fn a_segment_too_small_or_absent_is_not_split() {
        let range = ByteRange::new(0, 2 * SegmentPlan::MIN_SPLIT_SIZE - 2).unwrap();
        let mut plan = SegmentPlan::new(
            ByteCount::new(range.byte_count().get()),
            vec![Segment::new(range)],
        )
        .unwrap();
        assert_eq!(plan.largest_splittable(|_| true), None);
        assert_eq!(plan.split(0), Err(CoreError::SegmentTooSmallToSplit));
        assert_eq!(plan.split(7), Err(CoreError::SegmentIndexOutOfRange));
        assert_eq!(
            plan.record(7, ByteCount::new(1)),
            Err(CoreError::SegmentIndexOutOfRange)
        );
    }

    #[test]
    fn the_largest_eligible_remainder_is_chosen_first() {
        let mut plan = SegmentPlan::initial(
            ByteCount::new(16 * MIB),
            connections(4),
            RangeSupport::Supported,
        )
        .unwrap();
        // Reste de 0,5 Mio : sous le seuil de découpage (2 x 512 Kio).
        plan.record(1, ByteCount::new(3 * MIB + MIB / 2)).unwrap();
        plan.record(2, ByteCount::new(MIB)).unwrap();
        // Segments 0 et 3 ont le même reste (4 Mio) : le premier l'emporte.
        assert_eq!(plan.largest_splittable(|_| true), Some(0));
        assert_eq!(plan.largest_splittable(|i| i != 0), Some(3));
        assert_eq!(plan.largest_splittable(|i| i == 1), None);
    }

    fn segment(start: u64, end: u64) -> Segment {
        Segment::new(ByteRange::new(start, end).unwrap())
    }

    #[test]
    fn a_segment_never_records_more_than_its_range() {
        let range = ByteRange::new(100, 199).unwrap();
        assert_eq!(
            Segment::with_downloaded(range, ByteCount::new(101)),
            Err(CoreError::SegmentOverflow)
        );
        let mut segment = Segment::with_downloaded(range, ByteCount::new(60)).unwrap();
        assert_eq!(segment.remaining(), ByteCount::new(40));
        assert_eq!(
            segment.record(ByteCount::new(41)),
            Err(CoreError::SegmentOverflow)
        );
        assert_eq!(
            segment.downloaded(),
            ByteCount::new(60),
            "inchangé après un refus"
        );
        assert_eq!(
            segment.record(ByteCount::new(u64::MAX)),
            Err(CoreError::SegmentOverflow)
        );
        segment.record(ByteCount::new(40)).unwrap();
        assert!(segment.is_complete());
        assert_eq!(segment.remaining(), ByteCount::ZERO);
    }

    #[test]
    fn a_plan_accepts_an_exact_partition_and_sums_progress() {
        let first =
            Segment::with_downloaded(ByteRange::new(0, 9).unwrap(), ByteCount::new(10)).unwrap();
        let second =
            Segment::with_downloaded(ByteRange::new(10, 29).unwrap(), ByteCount::new(5)).unwrap();
        let plan =
            SegmentPlan::new(ByteCount::new(50), vec![first, second, segment(30, 49)]).unwrap();
        assert_eq!(plan.total(), ByteCount::new(50));
        assert_eq!(plan.segments().len(), 3);
        assert_eq!(plan.downloaded(), ByteCount::new(15));
        assert!(!plan.is_complete());
    }

    #[test]
    fn a_plan_refuses_holes_overlaps_and_wrong_ends() {
        let cases = [
            (50, vec![segment(0, 9), segment(11, 49)]),
            (50, vec![segment(0, 10), segment(10, 49)]),
            (50, vec![segment(1, 49)]),
            (50, vec![segment(0, 48)]),
            (50, vec![segment(0, 50)]),
            (50, vec![segment(10, 49), segment(0, 9)]),
            (50, vec![]),
            (0, vec![segment(0, 0)]),
        ];
        for (total, segments) in cases {
            assert_eq!(
                SegmentPlan::new(ByteCount::new(total), segments.clone()),
                Err(CoreError::PlanNotPartition),
                "{segments:?}"
            );
        }
    }

    #[test]
    fn an_empty_file_has_an_empty_complete_plan() {
        let plan = SegmentPlan::new(ByteCount::ZERO, Vec::new()).unwrap();
        assert!(plan.is_complete());
        assert_eq!(plan.downloaded(), ByteCount::ZERO);
    }

    #[test]
    fn the_last_byte_and_an_exact_double_minimum_can_still_be_split() {
        // Coupe sur le tout dernier octet : le nouveau segment n'en garde qu'un.
        let mut plan = SegmentPlan::new(ByteCount::new(100), vec![segment(0, 99)]).unwrap();
        assert_eq!(plan.split_at(0, 99), Ok(1));
        assert_eq!(plan.segments()[1].range(), ByteRange::new(99, 99).unwrap());
        // Reste d'exactement deux fois la taille minimale : deux moitiés égales.
        let size = 2 * SegmentPlan::MIN_SPLIT_SIZE;
        let mut plan = SegmentPlan::new(ByteCount::new(size), vec![segment(0, size - 1)]).unwrap();
        assert_eq!(plan.split(0), Ok(1));
        assert_eq!(
            plan.segments()[1].range(),
            ByteRange::new(size / 2, size - 1).unwrap()
        );
    }

    #[test]
    fn splitting_a_full_plan_names_the_count_it_would_reach() {
        let max = SegmentPlan::MAX_SEGMENTS;
        let total = 2 * u64::try_from(max).unwrap();
        let segments: Vec<Segment> = (0..total).step_by(2).map(|i| segment(i, i + 1)).collect();
        let mut plan = SegmentPlan::new(ByteCount::new(total), segments).unwrap();
        let full = Err(CoreError::PlanTooManySegments {
            count: max + 1,
            max,
        });
        assert_eq!(plan.split_at(0, 1), full);
        assert_eq!(plan.split(0), full);
    }

    #[test]
    fn a_plan_refuses_more_segments_than_the_limit() {
        let count = SegmentPlan::MAX_SEGMENTS + 1;
        let segments: Vec<Segment> = (0..u64::try_from(count).unwrap())
            .map(|i| segment(i, i))
            .collect();
        assert_eq!(
            SegmentPlan::new(ByteCount::new(u64::try_from(count).unwrap()), segments),
            Err(CoreError::PlanTooManySegments {
                count,
                max: SegmentPlan::MAX_SEGMENTS
            })
        );
    }

    /// Découpe `[0, total)` aux points donnés (triés, sans doublon, dans `1..total`).
    fn cut(total: u64, mut points: Vec<u64>) -> Vec<Segment> {
        points.retain(|p| *p > 0 && *p < total);
        points.sort_unstable();
        points.dedup();
        let mut segments = Vec::new();
        let mut start = 0;
        for point in points.into_iter().chain([total]) {
            segments.push(segment(start, point - 1));
            start = point;
        }
        segments
    }

    proptest! {
        #[test]
        fn every_cut_of_a_file_is_a_valid_plan(total in 1_u64..1_000_000, points in prop::collection::vec(0_u64..1_000_000, 0..40)) {
            let segments = cut(total, points);
            let plan = SegmentPlan::new(ByteCount::new(total), segments).unwrap();
            let covered = plan
                .segments()
                .iter()
                .map(|s| s.range().byte_count().get())
                .sum::<u64>();
            prop_assert_eq!(covered, total);
        }

        #[test]
        fn moving_any_boundary_breaks_the_plan(total in 3_u64..1_000_000, points in prop::collection::vec(1_u64..1_000_000, 1..40), which in any::<prop::sample::Index>(), grow in any::<bool>()) {
            let mut segments = cut(total, points);
            prop_assume!(segments.len() >= 2);
            let i = which.index(segments.len() - 1);
            let range = segments[i].range();
            // Fin du segment i décalée d'un octet : trou (plus court) ou chevauchement (plus long).
            let end = if grow {
                range.end_inclusive().checked_add(1)
            } else {
                range.end_inclusive().checked_sub(1)
            };
            prop_assume!(end.is_some_and(|end| end >= range.start()));
            segments[i] = segment(range.start(), end.unwrap());
            prop_assert_eq!(
                SegmentPlan::new(ByteCount::new(total), segments),
                Err(CoreError::PlanNotPartition)
            );
        }

        #[test]
        fn no_byte_is_lost_after_random_progress_and_splits(
            total in 1_u64..(64 * MIB),
            count in 1_u8..=16,
            steps in prop::collection::vec((any::<prop::sample::Index>(), 0_u64..(4 * MIB), any::<bool>()), 0..120),
        ) {
            let mut plan = SegmentPlan::initial(
                ByteCount::new(total),
                ConnectionCount::new(count).unwrap(),
                RangeSupport::Supported,
            )
            .unwrap();
            for (which, bytes, split) in steps {
                let before = plan.downloaded();
                if split {
                    if let Some(index) = plan.largest_splittable(|_| true) {
                        plan.split(index).unwrap();
                    }
                    prop_assert_eq!(plan.downloaded(), before, "un découpage ne perd aucun octet");
                } else {
                    let index = which.index(plan.segments().len());
                    let room = plan.segments()[index].remaining().get();
                    plan.record(index, ByteCount::new(bytes.min(room))).unwrap();
                    prop_assert!(plan.downloaded() >= before);
                }
                // Toujours une partition exacte, revérifiée par le constructeur.
                let rebuilt = SegmentPlan::new(plan.total(), plan.segments().to_vec());
                prop_assert_eq!(rebuilt.as_ref(), Ok(&plan));
                prop_assert!(plan.downloaded() <= plan.total());
            }
        }
    }
}
