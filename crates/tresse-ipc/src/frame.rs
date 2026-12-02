//! Trames : longueur sur 4 octets (petit-boutiste, ordre natif de Chrome sur nos plateformes) puis
//! JSON UTF-8 (BRW-03). Lecture toujours bornée (NEW-08) ; une trame incomplète est refusée (BRW-04).

use std::io::{ErrorKind, Read, Write};

use crate::IpcError;

/// Requête de l'extension, au plus.
pub const MAX_REQUEST: usize = 1024 * 1024;
/// Requête "liens", au plus (5 000 liens).
pub const MAX_LINKS_REQUEST: usize = 8 * 1024 * 1024;
/// Réponse, au plus (limite de Chrome pour un message vers l'extension).
pub const MAX_REPLY: usize = 1024 * 1024;

/// Longueur annoncée par un en-tête, refusée au-delà de `max`.
pub fn frame_len(header: [u8; 4], max: usize) -> Result<usize, IpcError> {
    let len = usize::try_from(u32::from_le_bytes(header)).unwrap_or(usize::MAX);
    if len > max {
        return Err(IpcError::TooLarge { len, max });
    }
    Ok(len)
}

/// Trame complète (en-tête + contenu).
pub fn encode_frame(payload: &[u8], max: usize) -> Result<Vec<u8>, IpcError> {
    let too_large = || IpcError::TooLarge {
        len: payload.len(),
        max,
    };
    if payload.len() > max {
        return Err(too_large());
    }
    let len = u32::try_from(payload.len()).map_err(|_| too_large())?;
    let mut frame = Vec::with_capacity(payload.len() + 4);
    frame.extend_from_slice(&len.to_le_bytes());
    frame.extend_from_slice(payload);
    Ok(frame)
}

/// Lit une trame ; `None` si le flux se ferme proprement avant tout octet.
pub fn read_frame(reader: &mut impl Read, max: usize) -> Result<Option<Vec<u8>>, IpcError> {
    let mut header = [0_u8; 4];
    let mut filled = 0;
    while filled < header.len() {
        let Some(rest) = header.get_mut(filled..) else {
            return Err(IpcError::Truncated);
        };
        match reader.read(rest) {
            Ok(0) if filled == 0 => return Ok(None),
            Ok(0) => return Err(IpcError::Truncated),
            Ok(read) => filled += read,
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => return Err(error.into()),
        }
    }
    let len = frame_len(header, max)?;
    let mut body = vec![0_u8; len];
    reader.read_exact(&mut body).map_err(|error| {
        if error.kind() == ErrorKind::UnexpectedEof {
            IpcError::Truncated
        } else {
            IpcError::Io(error)
        }
    })?;
    Ok(Some(body))
}

/// Écrit une trame et vide le tampon.
pub fn write_frame(writer: &mut impl Write, payload: &[u8], max: usize) -> Result<(), IpcError> {
    writer.write_all(&encode_frame(payload, max)?)?;
    writer.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{MAX_REQUEST, encode_frame, read_frame, write_frame};
    use crate::IpcError;

    #[test]
    fn brw_03_native_messages_are_length_prefixed_utf8() {
        let mut wire = Vec::new();
        write_frame(
            &mut wire,
            "{\"type\":\"ping\",\"é\":1}".as_bytes(),
            MAX_REQUEST,
        )
        .unwrap();
        assert_eq!(&wire[..4], &22_u32.to_le_bytes());
        let mut reader = wire.as_slice();
        let body = read_frame(&mut reader, MAX_REQUEST).unwrap().unwrap();
        assert_eq!(
            String::from_utf8(body).unwrap(),
            "{\"type\":\"ping\",\"é\":1}"
        );
        // Plus rien : fin propre.
        assert!(read_frame(&mut reader, MAX_REQUEST).unwrap().is_none());
    }

    #[test]
    fn brw_04_truncated_native_message_is_rejected() {
        let frame = encode_frame(b"{\"type\":\"ping\"}", MAX_REQUEST).unwrap();
        for cut in [1, 3, 5, frame.len() - 1] {
            let mut reader = &frame[..cut];
            assert!(
                matches!(
                    read_frame(&mut reader, MAX_REQUEST),
                    Err(IpcError::Truncated)
                ),
                "coupé à {cut}"
            );
        }
    }

    #[test]
    fn new_08_oversized_frames_are_refused_before_reading_them() {
        // 2 Mio annoncés : refusé sur l'en-tête, rien n'est alloué ni lu au-delà.
        let mut reader: &[u8] = &(2_u32 * 1024 * 1024).to_le_bytes();
        assert!(matches!(
            read_frame(&mut reader, MAX_REQUEST),
            Err(IpcError::TooLarge { .. })
        ));
        assert!(encode_frame(&vec![b' '; MAX_REQUEST + 1], MAX_REQUEST).is_err());
    }
}
