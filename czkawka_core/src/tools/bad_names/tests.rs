#[cfg(test)]
mod tests2 {
    use std::{
        fs,
        sync::{Arc, atomic::AtomicBool},
    };

    use crate::{
        common::{
            tool_data::CommonData,
            traits::{FixingItems, Search},
        },
        tools::bad_names::{BadNames, BadNamesParameters, NameFixerParams, NameIssues},
    };

    #[test]
    fn test_uppercase_extension_detection() {
        let temp_dir = tempfile::tempdir().unwrap();
        let test_file = temp_dir.path().join("test.TXT");
        fs::write(&test_file, "test").unwrap();

        let params = BadNamesParameters::new(NameIssues {
            uppercase_extension: true,
            emoji_used: false,
            space_at_start_or_end: false,
            non_ascii_graphical: false,
            restricted_charset_allowed: None,
            remove_duplicated_non_alphanumeric: false,
        });
        let mut bad_names = BadNames::new(params);
        bad_names
            .get_cd_mut()
            .directories
            .set_included_paths(vec![temp_dir.path().to_path_buf()]);

        let stop_flag = Arc::new(AtomicBool::new(false));
        bad_names.search(&stop_flag, None);

        assert_eq!(bad_names.get_bad_names_files().len(), 1);
        assert_eq!(bad_names.get_bad_names_files()[0].new_name, "test.txt");
    }

    #[test]
    fn test_fix_items_with_dry_run_does_not_rename() {
        let temp_dir = tempfile::tempdir().unwrap();
        let test_file = temp_dir.path().join("test.TXT");
        fs::write(&test_file, "test").unwrap();

        let params = BadNamesParameters::new(NameIssues {
            uppercase_extension: true,
            emoji_used: false,
            space_at_start_or_end: false,
            non_ascii_graphical: false,
            restricted_charset_allowed: None,
            remove_duplicated_non_alphanumeric: false,
        });
        let mut bad_names = BadNames::new(params);
        bad_names
            .get_cd_mut()
            .directories
            .set_included_paths(vec![temp_dir.path().to_path_buf()]);
        bad_names.set_dry_run(true);

        let stop_flag = Arc::new(AtomicBool::new(false));
        bad_names.search(&stop_flag, None);
        bad_names.fix_items(&stop_flag, None, NameFixerParams::default());

        let names: Vec<_> = fs::read_dir(temp_dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, vec!["test.TXT"]);
        assert_eq!(bad_names.get_bad_names_files().len(), 1);
    }

    #[test]
    fn test_emoji_detection() {
        let temp_dir = tempfile::tempdir().unwrap();
        let test_file = temp_dir.path().join("test😀.txt");
        fs::write(&test_file, "test").unwrap();

        let params = BadNamesParameters::new(NameIssues {
            uppercase_extension: false,
            emoji_used: true,
            space_at_start_or_end: false,
            non_ascii_graphical: false,
            restricted_charset_allowed: None,
            remove_duplicated_non_alphanumeric: false,
        });
        let mut bad_names = BadNames::new(params);
        bad_names
            .get_cd_mut()
            .directories
            .set_included_paths(vec![temp_dir.path().to_path_buf()]);

        let stop_flag = Arc::new(AtomicBool::new(false));
        bad_names.search(&stop_flag, None);

        assert_eq!(bad_names.get_bad_names_files().len(), 1);
        assert_eq!(bad_names.get_bad_names_files()[0].new_name, "test.txt");
    }

    #[test]
    fn test_space_at_start_end_stem_detection() {
        let temp_dir = tempfile::tempdir().unwrap();
        let test_file = temp_dir.path().join(" test .txt");
        fs::write(&test_file, "test").unwrap();

        let params = BadNamesParameters::new(NameIssues {
            uppercase_extension: false,
            emoji_used: false,
            space_at_start_or_end: true,
            non_ascii_graphical: false,
            restricted_charset_allowed: None,
            remove_duplicated_non_alphanumeric: false,
        });
        let mut bad_names = BadNames::new(params);
        bad_names
            .get_cd_mut()
            .directories
            .set_included_paths(vec![temp_dir.path().to_path_buf()]);

        let stop_flag = Arc::new(AtomicBool::new(false));
        bad_names.search(&stop_flag, None);

        assert_eq!(bad_names.get_bad_names_files().len(), 1);
        assert_eq!(bad_names.get_bad_names_files()[0].new_name, "test.txt");
    }

    #[test]
    fn test_space_at_start_end_extension_detection() {
        let temp_dir = tempfile::tempdir().unwrap();
        let test_file = temp_dir.path().join("test. txt ");
        fs::write(&test_file, "test").unwrap();

        let params = BadNamesParameters::new(NameIssues {
            uppercase_extension: false,
            emoji_used: false,
            space_at_start_or_end: true,
            non_ascii_graphical: false,
            restricted_charset_allowed: None,
            remove_duplicated_non_alphanumeric: false,
        });
        let mut bad_names = BadNames::new(params);
        bad_names
            .get_cd_mut()
            .directories
            .set_included_paths(vec![temp_dir.path().to_path_buf()]);

        let stop_flag = Arc::new(AtomicBool::new(false));
        bad_names.search(&stop_flag, None);

        assert_eq!(bad_names.get_bad_names_files().len(), 1);
        assert_eq!(bad_names.get_bad_names_files()[0].new_name, "test.txt");
    }

    #[test]
    fn test_non_ascii_graphical_detection() {
        let temp_dir = tempfile::tempdir().unwrap();
        let test_file = temp_dir.path().join("tëst.txt");
        fs::write(&test_file, "test").unwrap();

        let params = BadNamesParameters::new(NameIssues {
            uppercase_extension: false,
            emoji_used: false,
            space_at_start_or_end: false,
            non_ascii_graphical: true,
            restricted_charset_allowed: None,
            remove_duplicated_non_alphanumeric: false,
        });
        let mut bad_names = BadNames::new(params);
        bad_names
            .get_cd_mut()
            .directories
            .set_included_paths(vec![temp_dir.path().to_path_buf()]);

        let stop_flag = Arc::new(AtomicBool::new(false));
        bad_names.search(&stop_flag, None);

        assert_eq!(bad_names.get_bad_names_files().len(), 1);
        assert_eq!(bad_names.get_bad_names_files()[0].new_name, "test.txt");
    }

    #[test]
    fn test_restricted_charset_detection() {
        let temp_dir = tempfile::tempdir().unwrap();
        let test_file = temp_dir.path().join("test@file.txt");
        fs::write(&test_file, "test").unwrap();

        let params = BadNamesParameters::new(NameIssues {
            uppercase_extension: false,
            emoji_used: false,
            space_at_start_or_end: false,
            non_ascii_graphical: false,
            restricted_charset_allowed: Some(vec!['_', '-', ' ']),
            remove_duplicated_non_alphanumeric: false,
        });
        let mut bad_names = BadNames::new(params);
        bad_names
            .get_cd_mut()
            .directories
            .set_included_paths(vec![temp_dir.path().to_path_buf()]);

        let stop_flag = Arc::new(AtomicBool::new(false));
        bad_names.search(&stop_flag, None);

        assert_eq!(bad_names.get_bad_names_files().len(), 1);
        assert_eq!(bad_names.get_bad_names_files()[0].new_name, "testfile.txt");
    }

    #[test]
    fn test_duplicated_non_alphanumeric() {
        let temp_dir = tempfile::tempdir().unwrap();
        let test_file = temp_dir.path().join("test__file--name.txt");
        fs::write(&test_file, "test").unwrap();

        let params = BadNamesParameters::new(NameIssues {
            uppercase_extension: false,
            emoji_used: false,
            space_at_start_or_end: false,
            non_ascii_graphical: false,
            restricted_charset_allowed: None,
            remove_duplicated_non_alphanumeric: true,
        });
        let mut bad_names = BadNames::new(params);
        bad_names
            .get_cd_mut()
            .directories
            .set_included_paths(vec![temp_dir.path().to_path_buf()]);

        let stop_flag = Arc::new(AtomicBool::new(false));
        bad_names.search(&stop_flag, None);

        assert_eq!(bad_names.get_bad_names_files().len(), 1);
        assert_eq!(bad_names.get_bad_names_files()[0].new_name, "test_file-name.txt");
    }

    #[test]
    fn test_multiple_issues() {
        let temp_dir = tempfile::tempdir().unwrap();
        let test_file = temp_dir.path().join(" tëst😀 .TXT ");
        fs::write(&test_file, "test").unwrap();

        let mut bad_names = BadNames::new(BadNamesParameters::new(NameIssues::all()));
        bad_names
            .get_cd_mut()
            .directories
            .set_included_paths(vec![temp_dir.path().to_path_buf()]);

        let stop_flag = Arc::new(AtomicBool::new(false));
        bad_names.search(&stop_flag, None);

        assert_eq!(bad_names.get_bad_names_files().len(), 1);
        assert_eq!(bad_names.get_bad_names_files()[0].new_name, "test.txt");
    }

    use std::path::Path;

    use crate::tools::bad_names::core::check_and_generate_new_name;

    #[test]
    fn test_uppercase_extension_unit() {
        let check_params = NameIssues {
            uppercase_extension: true,
            ..NameIssues::default()
        };

        let mut errors = Vec::new();
        let test_cases = [
            ("test.TXT", "test.txt"),
            ("file.Jpg", "file.jpg"),
            ("document.PDF", "document.pdf"),
            ("image.PnG", "image.png"),
            ("video.MP4", "video.mp4"),
            ("archive.ZIP", "archive.zip"),
            ("data.CSV", "data.csv"),
            ("presentation.PPTX", "presentation.pptx"),
            ("script.Py", "script.py"),
            ("code.Js", "code.js"),
            ("style.Css", "style.css"),
            ("page.Html", "page.html"),
            ("config.Json", "config.json"),
            ("readme.Md", "readme.md"),
            ("Makefile.Mk", "Makefile.mk"),
            ("abc.cde.TXT", "abc.cde.txt"),
            ("file.backup.PDF", "file.backup.pdf"),
            ("my.file.name.JPG", "my.file.name.jpg"),
            ("test.1.2.3.Zip", "test.1.2.3.zip"),
            ("document.v2.0.Doc", "document.v2.0.doc"),
        ];

        for (input, expected_output) in test_cases {
            let path = Path::new(input);
            if let Some(new_name) = check_and_generate_new_name(path, &check_params) {
                if new_name != expected_output {
                    errors.push(format!(
                        "Input: '{input}', Expected: '{expected_output}', Got: '{new_name}'"
                    ));
                }

                let fixed_path = Path::new(&new_name);
                if check_and_generate_new_name(fixed_path, &check_params).is_some() {
                    errors.push(format!("Double fix should return None for: '{new_name}'"));
                }
            } else {
                errors.push(format!("Input: '{input}' was not fixed"));
            }
        }

        assert!(
            errors.is_empty(),
            "Uppercase extension tests failed:\n{}",
            errors.join("\n")
        );
    }

    #[test]
    fn test_emoji_removal_unit() {
        let check_params = NameIssues {
            emoji_used: true,
            ..NameIssues::default()
        };

        let mut errors = Vec::new();
        let test_cases = [
            ("test😀.txt", "test.txt"),
            ("file🎉🎊.doc", "file.doc"),
            ("image❤.png", "image.png"),
            ("video🔥.mp4", "video.mp4"),
            ("doc👍.pdf", "doc.pdf"),
            ("report😊😊😊.xlsx", "report.xlsx"),
            ("photo🌟.jpg", "photo.jpg"),
            ("music🎵🎶.mp3", "music.mp3"),
            ("readme📝.md", "readme.md"),
            ("party🎈🎉🎊🎁.txt", "party.txt"),
            ("love💕💖💗💘.doc", "love.doc"),
            ("fire🔥🔥🔥.log", "fire.log"),
            ("star⭐.txt", "star.txt"),
            ("food🍕🍔🍟.jpg", "food.jpg"),
            ("weather☀🌧⛈.csv", "weather.csv"),
            ("test😀.backup.txt", "test.backup.txt"),
            ("my.file🎉.doc", "my.file.doc"),
            ("archive.v1.2🔥.zip", "archive.v1.2.zip"),
        ];

        for (input, expected_output) in test_cases {
            let path = Path::new(input);
            if let Some(new_name) = check_and_generate_new_name(path, &check_params) {
                if new_name != expected_output {
                    errors.push(format!(
                        "Input: '{input}', Expected: '{expected_output}', Got: '{new_name}'"
                    ));
                }

                let fixed_path = Path::new(&new_name);
                if check_and_generate_new_name(fixed_path, &check_params).is_some() {
                    errors.push(format!("Double fix should return None for: '{new_name}'"));
                }
            } else {
                errors.push(format!("Input: '{input}' was not fixed"));
            }
        }

        assert!(errors.is_empty(), "Emoji removal tests failed:\n{}", errors.join("\n"));
    }

    #[test]
    fn test_space_at_start_end_unit() {
        let check_params = NameIssues {
            space_at_start_or_end: true,
            ..NameIssues::default()
        };

        let mut errors = Vec::new();
        let test_cases = [
            (" test.txt", "test.txt"),
            ("test .txt", "test.txt"),
            (" test .txt", "test.txt"),
            ("  test  .txt", "test.txt"),
            ("test. txt ", "test.txt"),
            ("   file   .doc", "file.doc"),
            ("image .png", "image.png"),
            (" video.mp4", "video.mp4"),
            ("document .pdf", "document.pdf"),
            (" report .xlsx", "report.xlsx"),
            ("     data     .csv", "data.csv"),
            ("photo . jpg ", "photo.jpg"),
            (" music .mp3", "music.mp3"),
            ("readme . md ", "readme.md"),
            ("  archive  . zip ", "archive.zip"),
            (" abc.cde.txt", "abc.cde.txt"),
            ("abc.cde .txt", "abc.cde.txt"),
            (" my.file.name .doc", "my.file.name.doc"),
            ("  test.1.2  . pdf ", "test.1.2.pdf"),
        ];

        for (input, expected_output) in test_cases {
            let path = Path::new(input);
            if let Some(new_name) = check_and_generate_new_name(path, &check_params) {
                if new_name != expected_output {
                    errors.push(format!(
                        "Input: '{input}', Expected: '{expected_output}', Got: '{new_name}'"
                    ));
                }

                let fixed_path = Path::new(&new_name);
                if check_and_generate_new_name(fixed_path, &check_params).is_some() {
                    errors.push(format!("Double fix should return None for: '{new_name}'"));
                }
            } else {
                errors.push(format!("Input: '{input}' was not fixed"));
            }
        }

        assert!(
            errors.is_empty(),
            "Space at start/end tests failed:\n{}",
            errors.join("\n")
        );
    }

    #[test]
    fn test_non_ascii_graphical_unit() {
        let check_params = NameIssues {
            non_ascii_graphical: true,
            ..NameIssues::default()
        };

        let mut errors = Vec::new();
        let test_cases = [
            ("tëst.txt", "test.txt"),
            ("café.pdf", "cafe.pdf"),
            ("Kraków.doc", "Krakow.doc"),
            ("Łódź.txt", "Lodz.txt"),
            ("naïve.doc", "naive.doc"),
            ("résumé.pdf", "resume.pdf"),
            ("São Paulo.txt", "Sao Paulo.txt"),
            ("Zürich.doc", "Zurich.doc"),
            ("Москва.txt", "Moskva.txt"),
            ("日本.txt", "Ri Ben.txt"),
            ("über.pdf", "uber.pdf"),
            ("señor.txt", "senor.txt"),
            ("Ærø.doc", "AEro.doc"),
            ("niño.txt", "nino.txt"),
            ("Björk.mp3", "Bjork.mp3"),
            ("François.doc", "Francois.doc"),
            ("Ñoño.txt", "Nono.txt"),
            ("Østergård.pdf", "Ostergard.pdf"),
            ("Łukasz.txt", "Lukasz.txt"),
            ("Müller.doc", "Muller.doc"),
            ("pièces", "pieces"),
            // (`•`->`*`, `¿`->`?`, unmapped->`[?]`); these must be stripped, not kept.
            ("a•b.txt", "ab.txt"),
            ("All Posts • Instagram(1).txt", "All Posts  Instagram(1).txt"),
            ("¿que.txt", "que.txt"),
            ("x\u{0378}y.txt", "xy.txt"),
        ];

        for (input, expected_output) in test_cases {
            let path = Path::new(input);
            if let Some(new_name) = check_and_generate_new_name(path, &check_params) {
                if new_name != expected_output {
                    errors.push(format!(
                        "Input: '{input}', Expected: '{expected_output}', Got: '{new_name}'"
                    ));
                }

                let fixed_path = Path::new(&new_name);
                if check_and_generate_new_name(fixed_path, &check_params).is_some() {
                    errors.push(format!("Double fix should return None for: '{new_name}'"));
                }
            } else {
                errors.push(format!("Input: '{input}' was not fixed"));
            }
        }

        assert!(
            errors.is_empty(),
            "Non-ASCII graphical tests failed:\n{}",
            errors.join("\n")
        );
    }

    #[test]
    fn test_restricted_charset_unit() {
        let check_params = NameIssues {
            restricted_charset_allowed: Some(vec!['_', '-', ' ']),
            ..NameIssues::default()
        };

        let mut errors = Vec::new();
        let test_cases = [
            ("test@file.txt", "testfile.txt"),
            ("my#doc.pdf", "mydoc.pdf"),
            ("file$name.doc", "filename.doc"),
            ("data%set.csv", "dataset.csv"),
            ("script&code.js", "scriptcode.js"),
            ("image*pic.png", "imagepic.png"),
            ("video(1).mp4", "video1.mp4"),
            ("photo[2].jpg", "photo2.jpg"),
            ("doc{test}.pdf", "doctest.pdf"),
            ("file|name.txt", "filename.txt"),
            ("test:file.doc", "testfile.doc"),
            ("name;value.csv", "namevalue.csv"),
            ("file'name.txt", "filename.txt"),
            ("test\"quote.doc", "testquote.doc"),
            ("data<less.xml", "dataless.xml"),
            ("file>more.txt", "filemore.txt"),
            ("question?.log", "question.log"),
            ("wild*.txt", "wild.txt"),
            ("comma,.csv", "comma.csv"),
        ];

        for (input, expected_output) in test_cases {
            let path = Path::new(input);
            if let Some(new_name) = check_and_generate_new_name(path, &check_params) {
                if new_name != expected_output {
                    errors.push(format!(
                        "Input: '{input}', Expected: '{expected_output}', Got: '{new_name}'"
                    ));
                }

                let fixed_path = Path::new(&new_name);
                if check_and_generate_new_name(fixed_path, &check_params).is_some() {
                    errors.push(format!("Double fix should return None for: '{new_name}'"));
                }
            } else {
                errors.push(format!("Input: '{input}' was not fixed"));
            }
        }

        assert!(
            errors.is_empty(),
            "Restricted charset tests failed:\n{}",
            errors.join("\n")
        );
    }

    #[test]
    fn test_duplicated_non_alphanumeric_unit() {
        let check_params = NameIssues {
            remove_duplicated_non_alphanumeric: true,
            ..NameIssues::default()
        };

        let mut errors = Vec::new();
        let test_cases = [
            ("test__file.txt", "test_file.txt"),
            ("my--doc.pdf", "my-doc.pdf"),
            ("file  name.doc", "file name.doc"),
            ("data...set.csv", "data.set.csv"),
            ("script___code.js", "script_code.js"),
            ("image---pic.png", "image-pic.png"),
            ("test____file----name.txt", "test_file-name.txt"),
            ("multiple   spaces.doc", "multiple spaces.doc"),
            ("under______score.log", "under_score.log"),
            ("dash-------line.txt", "dash-line.txt"),
            ("mixed__--__test.doc", "mixed_-_test.doc"),
            ("file,,,,name.csv", "file,name.csv"),
            ("test;;;;code.txt", "test;code.txt"),
            ("data::::value.xml", "data:value.xml"),
            ("triple___---...test.txt", "triple_-.test.txt"),
            ("many        spaces.doc", "many spaces.doc"),
            ("dots......dots.txt", "dots.dots.txt"),
            ("under_score.txt", "under_score.txt"),
            ("normal-file.txt", "normal-file.txt"),
        ];

        for (input, expected_output) in test_cases {
            let path = Path::new(input);
            let result = check_and_generate_new_name(path, &check_params);

            if input == expected_output {
                // No change expected
                if let Some(result) = result {
                    errors.push(format!("Input: '{input}' should not be modified but got: '{result}'"));
                }
            } else {
                // Change expected
                if let Some(new_name) = result {
                    if new_name != expected_output {
                        errors.push(format!(
                            "Input: '{input}', Expected: '{expected_output}', Got: '{new_name}'"
                        ));
                    }

                    let fixed_path = Path::new(&new_name);
                    if check_and_generate_new_name(fixed_path, &check_params).is_some() {
                        errors.push(format!("Double fix should return None for: '{new_name}'"));
                    }
                } else {
                    errors.push(format!("Input: '{input}' was not fixed"));
                }
            }
        }

        assert!(
            errors.is_empty(),
            "Duplicated non-alphanumeric tests failed:\n{}",
            errors.join("\n")
        );
    }

    #[test]
    fn test_combined_all_issues_unit() {
        let check_params = NameIssues {
            uppercase_extension: true,
            emoji_used: true,
            space_at_start_or_end: true,
            non_ascii_graphical: true,
            restricted_charset_allowed: Some(vec!['_', '-', ' ']),
            remove_duplicated_non_alphanumeric: true,
        };

        let mut errors = Vec::new();
        let test_cases = [
            (" tëst😀 .TXT ", "test.txt"),
            ("  café☕  .Pdf  ", "cafe.pdf"),
            (" über@file😊 .Txt ", "uberfile.txt"),
            ("test__😀__file.JPG", "test_file.jpg"),
            (" Kraków🎉 .Doc ", "Krakow.doc"),
            ("  résumé##  .PDF  ", "resume.pdf"),
            ("São Paulo  .TXT", "Sao Paulo.txt"),
            (" file___name😀😀.PNG ", "file_name.png"),
            ("test  @@  emoji🎉.MP4", "test emoji.mp4"),
            (" Łódź---file .CSV ", "Lodz-file.csv"),
            ("über__müller😊.XLSX", "uber_muller.xlsx"),
            (" data___set🔥 . JSON ", "data_set.json"),
            ("test  ##  ëmoji😀.Doc", "test emoji.doc"),
            (" François___Müller .PDF ", "Francois_Muller.pdf"),
            ("multi___issue___test😀😀 .TXT ", "multi_issue_test.txt"),
        ];

        for (input, expected_output) in test_cases {
            let path = Path::new(input);
            if let Some(new_name) = check_and_generate_new_name(path, &check_params) {
                if new_name != expected_output {
                    errors.push(format!(
                        "Input: '{input}', Expected: '{expected_output}', Got: '{new_name}'"
                    ));
                }

                let fixed_path = Path::new(&new_name);
                if check_and_generate_new_name(fixed_path, &check_params).is_some() {
                    errors.push(format!("Double fix should return None for: '{new_name}'"));
                }
            } else {
                errors.push(format!("Input: '{input}' was not fixed"));
            }
        }

        assert!(
            errors.is_empty(),
            "Combined all issues tests failed:\n{}",
            errors.join("\n")
        );
    }

    #[test]
    fn test_no_issues_no_changes() {
        let check_params = NameIssues::all();

        let mut errors = Vec::new();
        let test_cases = [
            "normal_file.txt",
            "test-file.doc",
            "MyDocument.pdf",
            "data_2024.csv",
            "image-001.jpg",
            "video_final.mp4",
            "report-2024-01.xlsx",
            "README.md",
            "config.json",
            "script.py",
        ];

        for input in test_cases {
            let path = Path::new(input);
            if let Some(new_name) = check_and_generate_new_name(path, &check_params) {
                errors.push(format!("Input: '{input}' should not be changed but got: '{new_name}'"));
            }
        }

        assert!(
            errors.is_empty(),
            "No issues no changes tests failed:\n{}",
            errors.join("\n")
        );
    }

    #[test]
    fn test_edge_cases_unit() {
        let check_params = NameIssues::all();

        let mut errors = Vec::new();
        let test_cases = [
            // Stems stripped to nothing or "." / ".." become the "empty" placeholder.
            ("😀.txt", "empty.txt"),
            ("   .TXT", "empty.txt"),
            ("😀😀😀.txt", "empty.txt"),
            ("___", "_"),
            ("---", "-"),
            ("...", "empty"),
            (" 😀 .TXT ", "empty.txt"),
            ("test.", "test"),
            (".test", ".test"),
        ];

        for (input, expected_output) in test_cases {
            let path = Path::new(input);
            let result = check_and_generate_new_name(path, &check_params);

            if input == expected_output {
                if let Some(new_name) = result {
                    errors.push(format!(
                        "Edge case input: '{input}' should not be modified but got: '{new_name}'"
                    ));
                }
            } else {
                if let Some(new_name) = result {
                    if new_name != expected_output {
                        errors.push(format!(
                            "Edge case input: '{input}', Expected: '{expected_output}', Got: '{new_name}'"
                        ));
                    }
                } else {
                    errors.push(format!("Edge case input: '{input}' was not fixed"));
                }
            }
        }

        assert!(errors.is_empty(), "Edge cases tests failed:\n{}", errors.join("\n"));
    }

    #[test]
    fn test_issue_2014_windows_illegal_transliterations() {
        let check_params = NameIssues {
            non_ascii_graphical: true,
            ..NameIssues::default()
        };

        let test_cases = [
            // Exact filename from issue #2014 (`≥` -> `>=`, `≤` -> `<=`, `⋆` -> `*`, `𐙚` -> unmapped).
            ("2025-01-04 (≥^≤) ⋆.𐙚˚.mp4", "2025-01-04 (=^=) .@.mp4"),
            // Every Windows-illegal ASCII char produced by deunicode (`*`, `?`, `<`, `>`, `:`, `"`, `|`, `/`, `\`).
            ("star⋆bullet•.txt", "starbullet.txt"),
            ("ask¿full？.txt", "askfull.txt"),
            ("a≤b≥c.txt", "a=b=c.txt"),
            ("«quote»‹angle›.txt", "quoteangle.txt"),
            ("time：12∶30.txt", "time1230.txt"),
            ("“hello”＂world＂.txt", "helloworld.txt"),
            ("pipe｜bar‖.txt", "pipebar.txt"),
            ("half½quarter¼.txt", "half12quarter14.txt"),
            ("slash⁄div÷full／.txt", "slashdivfull.txt"),
            ("back∖slash＼.txt", "backslash.txt"),
            // Extensions that transliterate into illegal characters or empty strings.
            ("video.m≥p4⋆", "video.m=p4"),
            ("report.t½xt", "report.t12xt"),
            ("note.𐙚", "note"),
            // All-illegal stem falls back to placeholder.
            ("⋆𐙚«».mp4", "empty.mp4"),
            // ASCII control characters are also stripped by non_ascii_graphical.
            ("ctrl\x01\x1f\x7fname.txt", "ctrlname.txt"),
        ];

        for (input, expected) in test_cases {
            let new_name = check_and_generate_new_name(Path::new(input), &check_params)
                .unwrap_or_else(|| panic!("Input '{input}' should have been fixed"));
            assert_eq!(new_name, expected, "Input: '{input}'");
            assert!(
                !new_name
                    .chars()
                    .any(|c| c.is_ascii_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')),
                "Generated name '{new_name}' for '{input}' still contains illegal characters"
            );
            assert_eq!(
                check_and_generate_new_name(Path::new(&new_name), &check_params),
                None,
                "Double fix should return None for '{new_name}'"
            );
        }
    }

    #[test]
    fn test_restricted_charset_rejects_illegal_chars_and_tofu() {
        // Even if illegal chars or brackets are listed in restricted_charset_allowed,
        // illegal filename chars must never be emitted and unmapped chars must not emit `[?]`.
        let check_params = NameIssues {
            restricted_charset_allowed: Some(vec![
                '[', ']', '_', '-', ' ', '"', ':', '<', '>', '/', '\\', '|', '?', '*',
            ]),
            ..NameIssues::default()
        };

        let test_cases = [
            ("file𐙚.mp4", "file.mp4"),
            ("keep[1]𐙚.mp4", "keep[1].mp4"),
            ("2025-01-04 (≥^≤) ⋆.𐙚˚.mp4", "2025-01-04  .mp4"),
            ("“quoted”：½∖｜.txt", "quoted12.txt"),
        ];

        for (input, expected) in test_cases {
            let new_name = check_and_generate_new_name(Path::new(input), &check_params)
                .unwrap_or_else(|| panic!("Input '{input}' should have been fixed"));
            assert_eq!(new_name, expected, "Input: '{input}'");
            assert_eq!(
                check_and_generate_new_name(Path::new(&new_name), &check_params),
                None,
                "Double fix should return None for '{new_name}'"
            );
        }
    }

    #[test]
    fn test_windows_reserved_names_and_trailing_dots_spaces() {
        let non_ascii = NameIssues {
            non_ascii_graphical: true,
            ..NameIssues::default()
        };

        let non_ascii_cases = [
            ("cón.txt", "con_.txt"),
            ("ÑUL.log", "NUL_.log"),
            ("ÄUX.mp3", "AUX_.mp3"),
            ("PRÑ.pdf", "PRN_.pdf"),
            ("ÇOM1.txt", "COM1_.txt"),
            ("ŁPT9.txt", "LPT9_.txt"),
            ("cón.tar.gz", "con_.tar.gz"),
            ("con .⋆", "con_"),
            ("con..⋆", "con_"),
            // Non-reserved lookalikes are not escaped.
            ("CÖM0.txt", "COM0.txt"),
            ("ŁPT0.txt", "LPT0.txt"),
            ("cónsole.txt", "console.txt"),
            ("äux1.txt", "aux1.txt"),
            // Trailing spaces/dots created by stripping chars are trimmed; dotfiles stay intact.
            ("file ⋆", "file"),
            ("file..⋆", "file"),
            ("file. ⋆", "file"),
            (".⋆", "empty"),
            ("..⋆", "empty"),
            (".café", ".cafe"),
        ];

        for (input, expected) in non_ascii_cases {
            let new_name = check_and_generate_new_name(Path::new(input), &non_ascii)
                .unwrap_or_else(|| panic!("Input '{input}' should have been fixed"));
            assert_eq!(new_name, expected, "Input: '{input}'");
            assert_eq!(
                check_and_generate_new_name(Path::new(&new_name), &non_ascii),
                None,
                "Double fix should return None for '{new_name}'"
            );
        }

        // Unchanged pure-ASCII reserved name is not spuriously flagged by non_ascii_graphical.
        assert_eq!(check_and_generate_new_name(Path::new("con.txt"), &non_ascii), None);

        // Space trimming turning a valid Windows name into a reserved name is also escaped.
        let space_only = NameIssues {
            space_at_start_or_end: true,
            ..NameIssues::default()
        };
        assert_eq!(
            check_and_generate_new_name(Path::new("  con.txt"), &space_only).as_deref(),
            Some("con_.txt")
        );

        // Emoji stripping turning a valid name into a reserved name or `.` / `..`.
        let emoji_only = NameIssues {
            emoji_used: true,
            ..NameIssues::default()
        };
        assert_eq!(
            check_and_generate_new_name(Path::new("con😀.tar.gz"), &emoji_only).as_deref(),
            Some("con_.tar.gz")
        );
        assert_eq!(
            check_and_generate_new_name(Path::new(".😀"), &emoji_only).as_deref(),
            Some("empty")
        );
        assert_eq!(
            check_and_generate_new_name(Path::new("..😀"), &emoji_only).as_deref(),
            Some("empty")
        );

        // Reserved escape remains idempotent even when '_' is not in restricted_charset_allowed.
        let dash_only = NameIssues {
            restricted_charset_allowed: Some(vec!['-']),
            ..NameIssues::default()
        };
        let fixed = check_and_generate_new_name(Path::new("con@.txt"), &dash_only).unwrap();
        assert_eq!(fixed, "con_.txt");
        assert_eq!(check_and_generate_new_name(Path::new(&fixed), &dash_only), None);
    }

    #[test]
    fn test_arabic_and_unicode_filenames() {
        let non_ascii = NameIssues {
            non_ascii_graphical: true,
            ..NameIssues::default()
        };

        let test_cases = [
            ("مرحبا.txt", "mrHb.txt"),
            // Arabic question mark U+061F (`؟` -> `?`) must be dropped.
            ("ملف؟.txt", "mlf.txt"),
            // Arabic date separator U+060D (`؍` -> `/`) must be dropped, not become a path separator.
            ("٢٠٢٦؍٠١.txt", "202601.txt"),
            // Arabic five-pointed star U+066D (`٭` -> `*`) must be dropped.
            ("نجم٭.txt", "njm.txt"),
            // Arabic guillemets (`«»` -> `<<>>`) must be dropped.
            ("كتاب «العربية».pdf", "ktb l`rby@.pdf"),
            // Arabic text with fraction (`½` -> `1/2` -> `12`).
            ("نصف ½.txt", "nSf 12.txt"),
        ];

        for (input, expected) in test_cases {
            let new_name = check_and_generate_new_name(Path::new(input), &non_ascii)
                .unwrap_or_else(|| panic!("Input '{input}' should have been fixed"));
            assert_eq!(new_name, expected, "Input: '{input}'");
            assert_eq!(
                check_and_generate_new_name(Path::new(&new_name), &non_ascii),
                None,
                "Double fix should return None for '{new_name}'"
            );
        }
    }

    #[test]
    fn test_all_unicode_chars_produce_valid_filename_chars() {
        let non_ascii = NameIssues {
            non_ascii_graphical: true,
            ..NameIssues::default()
        };

        for ch in '\u{0080}'..=char::MAX {
            let input = format!("a{ch}b.txt");
            if let Some(new_name) = check_and_generate_new_name(Path::new(&input), &non_ascii) {
                assert!(
                    !new_name.chars().any(|c| {
                        c.is_ascii_control()
                            || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '[' | ']')
                    }),
                    "Unicode U+{:04X} produced illegal name '{new_name}'",
                    ch as u32
                );
            }
        }
    }

    #[test]
    fn test_fix_bad_names_issue_2014_and_fraction_end_to_end() {
        use crate::{common::traits::FixingItems, tools::bad_names::NameFixerParams};

        let temp_dir = tempfile::tempdir().unwrap();
        let issue_file = temp_dir.path().join("2025-01-04 (≥^≤) ⋆.𐙚˚.mp4");
        let fraction_file = temp_dir.path().join("½.txt");
        let arabic_file = temp_dir.path().join("ملف؟.txt");
        fs::write(&issue_file, "video").unwrap();
        fs::write(&fraction_file, "half").unwrap();
        fs::write(&arabic_file, "arabic").unwrap();

        let params = BadNamesParameters::new(NameIssues {
            uppercase_extension: true,
            emoji_used: true,
            space_at_start_or_end: true,
            non_ascii_graphical: true,
            restricted_charset_allowed: None,
            remove_duplicated_non_alphanumeric: false,
        });
        let mut bad_names = BadNames::new(params);
        bad_names
            .get_cd_mut()
            .directories
            .set_included_paths(vec![temp_dir.path().to_path_buf()]);

        let stop_flag = Arc::new(AtomicBool::new(false));
        bad_names.search(&stop_flag, None);
        assert_eq!(bad_names.get_bad_names_files().len(), 3);

        bad_names.fix_items(&stop_flag, None, NameFixerParams::default());
        assert!(
            bad_names.get_cd().text_messages.warnings.is_empty(),
            "Unexpected warnings: {:?}",
            bad_names.get_cd().text_messages.warnings
        );
        assert!(temp_dir.path().join("2025-01-04 (=^=) .@.mp4").exists());
        assert!(temp_dir.path().join("12.txt").exists());
        assert!(temp_dir.path().join("mlf.txt").exists());
    }

    #[test]
    fn test_idempotency_across_dot_layout_changes() {
        let krokiet_defaults = NameIssues {
            uppercase_extension: true,
            emoji_used: true,
            space_at_start_or_end: true,
            non_ascii_graphical: true,
            restricted_charset_allowed: None,
            remove_duplicated_non_alphanumeric: false,
        };
        let all_issues = NameIssues::all();
        let non_ascii_only = NameIssues {
            non_ascii_graphical: true,
            ..NameIssues::default()
        };

        let krokiet_cases = [
            ("photo.JPG.⋆", "photo.jpg"),
            ("photo.JPG.", "photo.jpg"),
            ("photo .jpg.⋆", "photo.jpg"),
            ("photo. jpg.⋆", "photo.jpg"),
            ("   .txt.⋆", ".txt"),
            ("photo．JPG", "photo.jpg"),
            ("photo…JPG", "photo...jpg"),
            ("photo ． jpg", "photo.jpg"),
            ("cón．JPG．⋆", "con_.jpg"),
            ("photo.JPG.⋆.⋆.⋆", "photo.jpg"),
        ];

        for (input, expected) in krokiet_cases {
            let fixed = check_and_generate_new_name(Path::new(input), &krokiet_defaults)
                .unwrap_or_else(|| panic!("Input '{input}' should have been fixed"));
            assert_eq!(fixed, expected, "krokiet_defaults input: '{input}'");
            assert_eq!(
                check_and_generate_new_name(Path::new(&fixed), &krokiet_defaults),
                None,
                "Pass 2 must return None for '{fixed}' (from '{input}')"
            );
        }

        let all_issues_cases = [
            ("photo.JPG.⋆", "photo.jpg"),
            ("photo.JPG.", "photo.jpg"),
            ("photo .jpg.⋆", "photo.jpg"),
            ("photo. jpg.⋆", "photo.jpg"),
            ("   .txt.⋆", ".txt"),
            ("photo．JPG", "photo.jpg"),
            ("photo…JPG", "photo.jpg"),
            ("photo ． jpg", "photo.jpg"),
            ("cón．JPG．⋆", "con_.jpg"),
            ("photo.JPG.⋆.⋆.⋆", "photo.jpg"),
        ];

        for (input, expected) in all_issues_cases {
            let fixed = check_and_generate_new_name(Path::new(input), &all_issues)
                .unwrap_or_else(|| panic!("Input '{input}' should have been fixed"));
            assert_eq!(fixed, expected, "all_issues input: '{input}'");
            assert_eq!(
                check_and_generate_new_name(Path::new(&fixed), &all_issues),
                None,
                "Pass 2 must return None for '{fixed}' (from '{input}')"
            );
        }

        // Disappearing extension exposing an empty whitespace stem when space_at_start_or_end is off.
        let fixed = check_and_generate_new_name(Path::new("   .txt.⋆"), &non_ascii_only).unwrap();
        assert_eq!(fixed, "empty.txt");
        assert_eq!(check_and_generate_new_name(Path::new(&fixed), &non_ascii_only), None);
    }
}
