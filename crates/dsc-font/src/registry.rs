//! Windows' per-user font registrations: a value per font file under
//! `HKCU\Software\Microsoft\Windows NT\CurrentVersion\Fonts`, named for the
//! font and its type, holding the file's full path.

use crate::error::Error;

/// A registry value: its name and the path it holds.
#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Value {
    pub name: String,
    pub data: String,
}

/// The value that registers the font file `file`, by its type, or none
/// when the file isn't a font Windows registers.
#[must_use]
pub fn name(file: &str) -> Option<String> {
    let (stem, extension) = file.rsplit_once('.')?;
    kind(extension).map(|kind| format!("{stem} ({kind})"))
}

/// The type Windows registers a font file with `extension` as, or none when
/// such a file isn't a font it registers.
#[must_use]
pub fn kind(extension: &str) -> Option<&'static str> {
    match extension.to_ascii_lowercase().as_str() {
        "ttf" | "ttc" => Some("TrueType"),
        "otf" => Some("OpenType"),
        _ => None,
    }
}

/// `data` split at its last separator into directory and file name.
fn split(data: &str) -> Option<(&str, &str)> {
    data.rsplit_once('\\')
}

/// Whether the value holding `data` belongs to the fonts of `dir`: it
/// points into `dir`, or at another copy of one of its `fonts` in the font
/// folder `dir` sits in, where an earlier installer put them. Paths compare
/// the way Windows compares them, without case.
fn is_ours(data: &str, dir: &str, fonts: &[&str]) -> bool {
    let folder = split(dir).map(|(folder, _)| folder);
    split(data).is_some_and(|(parent, file)| {
        parent.eq_ignore_ascii_case(dir)
            || (folder.is_some_and(|folder| parent.eq_ignore_ascii_case(folder))
                && fonts.iter().any(|font| font.eq_ignore_ascii_case(file)))
    })
}

/// What brings the registrations of the fonts in `dir` up to date.
#[derive(Debug, PartialEq, Eq, Default)]
pub struct Changes {
    /// Values to write, new or pointing elsewhere now.
    pub write: Vec<Value>,
    /// Names of values that point into `dir` at a file no longer there, or
    /// at another copy of one of its fonts.
    pub remove: Vec<String>,
    /// The files that values being removed or repointed held, for the
    /// session to unload.
    pub unload: Vec<String>,
}

impl Changes {
    /// Whether the registrations are already up to date.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.write.is_empty() && self.remove.is_empty()
    }
}

/// The changes that register each font of `files`, the file names in
/// `dir`, given the `values` registered now. A value pointing into `dir`,
/// or at another copy of one of its fonts under any name, gives way to the
/// font's own; other values are left alone.
///
/// # Errors
///
/// When two fonts of `files` would register under the same name.
pub fn changes(dir: &str, files: &[String], values: &[Value]) -> Result<Changes, Error> {
    let wanted: Vec<Value> = files
        .iter()
        .filter_map(|file| {
            name(file).map(|name| Value {
                name,
                data: format!("{dir}\\{file}"),
            })
        })
        .collect();
    if let Some(name) = wanted.iter().enumerate().find_map(|(index, want)| {
        wanted[..index]
            .iter()
            .any(|other| other.name.eq_ignore_ascii_case(&want.name))
            .then_some(&want.name)
    }) {
        return Err(Error::NameClash {
            dir: dir.to_owned(),
            name: name.clone(),
        });
    }
    let write = wanted
        .iter()
        .filter(|want| {
            !values.iter().any(|value| {
                value.name.eq_ignore_ascii_case(&want.name)
                    && value.data.eq_ignore_ascii_case(&want.data)
            })
        })
        .cloned()
        .collect();
    let fonts: Vec<&str> = files
        .iter()
        .filter(|file| name(file).is_some())
        .map(String::as_str)
        .collect();
    let wanted_as = |value: &Value| {
        wanted
            .iter()
            .find(|want| want.name.eq_ignore_ascii_case(&value.name))
    };
    let removed: Vec<&Value> = values
        .iter()
        .filter(|value| is_ours(&value.data, dir, &fonts) && wanted_as(value).is_none())
        .collect();
    let repointed = values.iter().filter(|value| {
        wanted_as(value).is_some_and(|want| !want.data.eq_ignore_ascii_case(&value.data))
    });
    Ok(Changes {
        write,
        remove: removed.iter().map(|value| value.name.clone()).collect(),
        unload: removed
            .iter()
            .copied()
            .chain(repointed)
            .map(|value| value.data.clone())
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::{Changes, Value, changes, name};
    use crate::error::Error;

    const PARENT: &str = r"C:\Users\me\AppData\Local\Microsoft\Windows\Fonts";

    const DIR: &str = r"C:\Users\me\AppData\Local\Microsoft\Windows\Fonts\Pack";

    fn value(name: &str, data: &str) -> Value {
        Value {
            name: name.to_owned(),
            data: data.to_owned(),
        }
    }

    fn files(names: &[&str]) -> Vec<String> {
        names.iter().map(|&name| name.to_owned()).collect()
    }

    fn plan(names: &[&str], current: &[Value]) -> Changes {
        changes(DIR, &files(names), current).expect("changes")
    }

    #[test]
    fn names_a_truetype_font() {
        assert_eq!(
            name("Mono-Regular.ttf").as_deref(),
            Some("Mono-Regular (TrueType)")
        );
    }

    #[test]
    fn names_a_truetype_collection() {
        assert_eq!(name("Mono.TTC").as_deref(), Some("Mono (TrueType)"));
    }

    #[test]
    fn names_an_opentype_font() {
        assert_eq!(
            name("Mono-Regular.otf").as_deref(),
            Some("Mono-Regular (OpenType)")
        );
    }

    #[test]
    fn names_no_value_for_a_file_that_is_no_font() {
        assert_eq!(name("LICENSE"), None);
    }

    #[test]
    fn registers_a_font_with_no_value() {
        assert_eq!(
            plan(&["Mono.ttf"], &[]).write,
            [value("Mono (TrueType)", &format!(r"{DIR}\Mono.ttf"))]
        );
    }

    #[test]
    fn skips_a_file_that_is_no_font() {
        assert_eq!(plan(&["README.md"], &[]), Changes::default());
    }

    #[test]
    fn keeps_a_value_already_pointing_at_the_font() {
        let current = [value("Mono (TrueType)", &format!(r"{DIR}\Mono.ttf"))];
        assert!(plan(&["Mono.ttf"], &current).is_empty());
    }

    #[test]
    fn compares_paths_without_case() {
        let current = [value(
            "Mono (TrueType)",
            &format!(r"{}\mono.TTF", DIR.to_uppercase()),
        )];
        assert!(plan(&["Mono.ttf"], &current).is_empty());
    }

    #[test]
    fn repoints_a_value_holding_another_copy_of_the_font() {
        let current = [value(
            "Mono (TrueType)",
            r"C:\Users\me\AppData\Local\Microsoft\Windows\Fonts\Mono.ttf",
        )];
        assert_eq!(
            plan(&["Mono.ttf"], &current).write,
            [value("Mono (TrueType)", &format!(r"{DIR}\Mono.ttf"))]
        );
    }

    #[test]
    fn removes_a_value_of_another_name_holding_another_copy_of_the_font() {
        let current = [value(
            "Mono Regular (TrueType)",
            r"C:\Users\me\AppData\Local\Microsoft\Windows\Fonts\Mono.ttf",
        )];
        assert_eq!(
            plan(&["Mono.ttf"], &current).remove,
            ["Mono Regular (TrueType)"]
        );
    }

    #[test]
    fn removes_a_value_for_a_font_gone_from_the_directory() {
        let current = [value("Old (TrueType)", &format!(r"{DIR}\Old.ttf"))];
        assert_eq!(plan(&[], &current).remove, ["Old (TrueType)"]);
    }

    #[test]
    fn leaves_a_value_pointing_outside_the_directory() {
        let current = [value("Arial (TrueType)", r"C:\Fonts\arial.ttf")];
        assert!(plan(&[], &current).is_empty());
    }

    #[test]
    fn leaves_a_value_pointing_into_a_sibling_with_a_longer_name() {
        let current = [value("Old (TrueType)", &format!(r"{DIR}Extra\Old.ttf"))];
        assert!(plan(&[], &current).is_empty());
    }

    #[test]
    fn leaves_a_value_holding_a_same_named_file_in_an_unrelated_directory() {
        let current = [value("Other Mono (TrueType)", r"C:\Elsewhere\Mono.ttf")];
        assert_eq!(plan(&["Mono.ttf"], &current).remove, Vec::<String>::new());
    }

    #[test]
    fn refuses_two_fonts_that_register_under_one_name() {
        assert!(matches!(
            changes(DIR, &files(&["Mono.ttf", "Mono.ttc"]), &[]),
            Err(Error::NameClash { name, .. }) if name == "Mono (TrueType)"
        ));
    }

    #[test]
    fn unloads_the_copy_a_repointed_value_held() {
        let current = [value("Mono (TrueType)", &format!(r"{PARENT}\Mono.ttf"))];
        assert_eq!(
            plan(&["Mono.ttf"], &current).unload,
            [format!(r"{PARENT}\Mono.ttf")]
        );
    }

    #[test]
    fn unloads_the_font_a_removed_value_held() {
        let current = [value("Old (TrueType)", &format!(r"{DIR}\Old.ttf"))];
        assert_eq!(plan(&[], &current).unload, [format!(r"{DIR}\Old.ttf")]);
    }
}
