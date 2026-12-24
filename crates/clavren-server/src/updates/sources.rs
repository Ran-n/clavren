// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:50.227986
//+ Revised: 	2026/11/22 00:10:50.227986
// -----------------------------------------------------------------------------

//! The status line about the two forges the update check asks (GitHub and GitLab): when one
//! fails and the other answers, the dashboard says so.

use super::files::SourceAnswer;

/// Says which forge failed when the other one answered. A failed check already names both.
pub fn note(sources: &[SourceAnswer], failed: bool) -> Option<String> {
    if failed {
        return None;
    }
    let (down, up): (Vec<_>, Vec<_>) = sources.iter().partition(|source| !source.ok);
    let (down, up) = (down.first()?, up.first()?);
    let reason = down.reason.as_deref().map(|reason| format!(" ({reason})")).unwrap_or_default();
    Some(format!("{} didn't answer{reason}; checked {}.", forge_label(&down.name), forge_label(&up.name)))
}

fn forge_label(name: &str) -> &str {
    match name {
        "github" => "GitHub",
        "gitlab" => "GitLab",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(name: &str, reason: Option<&str>) -> SourceAnswer {
        SourceAnswer { name: name.into(), ok: reason.is_none(), reason: reason.map(str::to_string) }
    }

    #[test]
    fn both_answering_needs_no_note() {
        assert_eq!(note(&[answer("github", None), answer("gitlab", None)], false), None);
        assert_eq!(note(&[], false), None);
    }

    #[test]
    fn names_the_forge_that_failed_and_the_one_used() {
        let sources = [answer("github", Some("the request timed out")), answer("gitlab", None)];
        assert_eq!(
            note(&sources, false).as_deref(),
            Some("GitHub didn't answer (the request timed out); checked GitLab.")
        );
        let sources = [answer("github", None), answer("gitlab", Some("the server answered 503"))];
        assert_eq!(
            note(&sources, false).as_deref(),
            Some("GitLab didn't answer (the server answered 503); checked GitHub.")
        );
    }

    #[test]
    fn a_failed_check_has_its_own_error_instead() {
        let sources = [answer("github", Some("a")), answer("gitlab", Some("b"))];
        assert_eq!(note(&sources, true), None);
        assert_eq!(note(&sources, false), None);
    }
}
