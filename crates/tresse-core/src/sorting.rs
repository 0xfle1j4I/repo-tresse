//! Choix de la catégorie et du dossier de rangement d'un téléchargement (REL-13 à REL-18).

use crate::{Category, FileName, SaveDir};

/// Rangement par type, réglable (REL-16).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Sorting {
    /// Chaque catégorie dans son sous-dossier du dossier principal.
    #[default]
    ByCategory,
    /// Tout dans le dossier principal.
    Off,
}

/// Catégorie d'un fichier : le nom tiré de l'adresse décide s'il désigne un type connu ; sinon le
/// nom donné par le serveur (en-tête `Content-Disposition`), connu après la sonde (REL-14).
pub fn category_from_names(
    from_url: Option<&FileName>,
    from_server: Option<&FileName>,
) -> Category {
    let from_url = from_url.map_or(Category::Other, Category::from_file_name);
    if from_url == Category::Other {
        from_server.map_or(Category::Other, Category::from_file_name)
    } else {
        from_url
    }
}

/// Dossier d'un nouveau téléchargement, décidé une fois à sa création puis gardé :
/// - un dossier choisi à la main est toujours respecté (REL-15) ;
/// - rangement désactivé : le dossier principal (REL-16) ;
/// - sinon le sous-dossier de la catégorie, dans le dossier principal (REL-13, REL-17, REL-18) ;
///   si ce chemin dépassait la longueur permise, le dossier principal.
pub fn save_dir_for(
    main: &SaveDir,
    sorting: Sorting,
    chosen: Option<SaveDir>,
    category: Category,
) -> SaveDir {
    if let Some(chosen) = chosen {
        return chosen;
    }
    match sorting {
        Sorting::Off => main.clone(),
        Sorting::ByCategory => FileName::new(category.folder_name())
            .and_then(|folder| main.child(&folder))
            .unwrap_or_else(|_| main.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::{Sorting, category_from_names, save_dir_for};
    use crate::{Category, FileName, SaveDir};

    fn main_dir() -> SaveDir {
        SaveDir::new(std::env::temp_dir().join("Tresse")).unwrap()
    }

    fn name(text: &str) -> FileName {
        FileName::new(text).unwrap()
    }

    #[test]
    fn rel_13_files_are_sorted_into_the_folder_of_their_type() {
        let main = main_dir();
        for (category, folder) in [
            (Category::Archives, "Archives"),
            (Category::Documents, "Documents"),
            (Category::Programs, "Programmes"),
            (Category::Images, "Images"),
            (Category::Other, "Autres"),
        ] {
            let dir = save_dir_for(&main, Sorting::ByCategory, None, category);
            assert_eq!(dir.as_path(), main.as_path().join(folder));
        }
    }

    #[test]
    fn rel_14_the_name_given_by_the_server_chooses_the_folder() {
        let from_url = name("download.php");
        let from_server = name("rapport-annuel.pdf");
        assert_eq!(
            category_from_names(Some(&from_url), Some(&from_server)),
            Category::Documents
        );
        assert_eq!(
            category_from_names(None, Some(&from_server)),
            Category::Documents
        );
        // L'adresse dit déjà le type : elle décide.
        let iso = name("debian-13.iso");
        assert_eq!(
            category_from_names(Some(&iso), Some(&from_server)),
            Category::Archives
        );
        assert_eq!(category_from_names(None, None), Category::Other);
    }

    #[test]
    fn rel_15_a_folder_chosen_by_hand_is_kept() {
        let chosen = SaveDir::new(std::env::temp_dir().join("Ailleurs")).unwrap();
        for sorting in [Sorting::ByCategory, Sorting::Off] {
            let dir = save_dir_for(&main_dir(), sorting, Some(chosen.clone()), Category::Videos);
            assert_eq!(dir, chosen);
        }
    }

    #[test]
    fn rel_16_sorting_can_be_turned_off() {
        let main = main_dir();
        for category in Category::ALL {
            assert_eq!(save_dir_for(&main, Sorting::Off, None, category), main);
        }
        assert_eq!(Sorting::default(), Sorting::ByCategory);
    }

    #[test]
    fn rel_18_category_folders_are_created_inside_the_main_folder() {
        let main = main_dir();
        for category in Category::ALL {
            let dir = save_dir_for(&main, Sorting::ByCategory, None, category);
            assert_eq!(dir.as_path().parent(), Some(main.as_path()));
        }
    }

    #[test]
    fn a_main_folder_at_the_length_limit_keeps_everything_inside_it() {
        let base = std::env::temp_dir();
        let overhead = base.join("a").as_os_str().len() - 1;
        let main = SaveDir::new(base.join("a".repeat(SaveDir::MAX_LEN - overhead))).unwrap();
        assert_eq!(
            save_dir_for(&main, Sorting::ByCategory, None, Category::Programs),
            main
        );
    }
}
