//! The record `PSResourceGet` keeps beside an installed module,
//! `PSGetModuleInfo.xml`: a PowerShell `CliXml` object whose string properties
//! are `<S N="Name">value</S>` elements.

use crate::error::Error;

/// The repository `record` says the module was installed from.
///
/// # Errors
///
/// When the record isn't XML or names no repository.
pub fn repository(record: &str) -> Result<String, Error> {
    let document = parse(record)?;
    let node = property(&document, "Repository")?;
    Ok(node.text().unwrap_or_default().to_owned())
}

/// `record` with its source rewritten to `repository` at `uri`.
///
/// # Errors
///
/// When the record isn't XML or lacks either property to rewrite.
pub fn rewrite(record: &str, repository: &str, uri: &str) -> Result<String, Error> {
    let document = parse(record)?;
    let mut edits = [
        (
            property(&document, "Repository")?.range(),
            "Repository",
            repository,
        ),
        (
            property(&document, "RepositorySourceLocation")?.range(),
            "RepositorySourceLocation",
            uri,
        ),
    ];
    /* Splicing from the end keeps the earlier ranges valid. */
    edits.sort_by_key(|(range, _, _)| std::cmp::Reverse(range.start));
    let mut rewritten = record.to_owned();
    for (range, name, value) in edits {
        rewritten.replace_range(range, &format!(r#"<S N="{name}">{}</S>"#, escape(value)));
    }
    Ok(rewritten)
}

fn parse(record: &str) -> Result<roxmltree::Document<'_>, Error> {
    roxmltree::Document::parse(record).map_err(|source| Error::RecordUnparsable { source })
}

/// The `<S N="{name}">` element of `document`.
fn property<'a>(
    document: &'a roxmltree::Document<'a>,
    name: &str,
) -> Result<roxmltree::Node<'a, 'a>, Error> {
    document
        .descendants()
        .find(|node| node.tag_name().name() == "S" && node.attribute("N") == Some(name))
        .ok_or_else(|| Error::RecordPropertyMissing {
            name: name.to_owned(),
        })
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::{repository, rewrite};
    use crate::error::Error;

    /* A record trimmed from one Install-PSResource wrote from a local repository. */
    const LOCAL: &str = r#"<Objs Version="1.1.0.1" xmlns="http://schemas.microsoft.com/powershell/2004/04">
  <Obj RefId="0">
    <MS>
      <S N="Name">posh-git</S>
      <S N="RepositorySourceLocation">file:///C:/cache</S>
      <S N="Repository">dsc-ps-module-42</S>
      <S N="PackageManagementProvider">NuGet</S>
    </MS>
  </Obj>
</Objs>"#;

    #[test]
    fn reads_the_repository() {
        assert_eq!(repository(LOCAL).ok(), Some("dsc-ps-module-42".to_owned()));
    }

    #[test]
    fn refuses_a_record_naming_no_repository() {
        assert!(matches!(
            repository(r#"<Objs><Obj><MS><S N="Name">posh-git</S></MS></Obj></Objs>"#),
            Err(Error::RecordPropertyMissing { name }) if name == "Repository"
        ));
    }

    #[test]
    fn rewrites_the_repository() {
        let rewritten = rewrite(
            LOCAL,
            "PSGallery",
            "https://www.powershellgallery.com/api/v2",
        );
        assert_eq!(
            rewritten.and_then(|record| repository(&record)).ok(),
            Some("PSGallery".to_owned())
        );
    }

    #[test]
    fn rewrites_the_source_location() {
        assert_eq!(
            rewrite(
                LOCAL,
                "PSGallery",
                "https://www.powershellgallery.com/api/v2"
            )
            .ok(),
            Some(
                LOCAL
                    .replace(
                        "file:///C:/cache",
                        "https://www.powershellgallery.com/api/v2"
                    )
                    .replace("dsc-ps-module-42", "PSGallery")
            )
        );
    }

    #[test]
    fn escapes_markup_in_the_rewritten_values() {
        assert!(
            rewrite(LOCAL, "A&B", "https://feed/?a=1&b=<2>")
                .is_ok_and(|record| record.contains(r#"<S N="Repository">A&amp;B</S>"#)
                    && record.contains("https://feed/?a=1&amp;b=&lt;2&gt;"))
        );
    }

    #[test]
    fn refuses_to_rewrite_a_record_without_a_source_location() {
        assert!(
            rewrite(
                r#"<Objs><Obj><MS><S N="Repository">x</S></MS></Obj></Objs>"#,
                "PSGallery",
                "https://feed"
            )
            .is_err_and(|error| matches!(
                error,
                Error::RecordPropertyMissing { name } if name == "RepositorySourceLocation"
            ))
        );
    }
}
