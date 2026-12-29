/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 12:43:19.981421
+ Revised: 	2026/12/29 12:43:19.981421
*/

//! Arguments that would be read as something other than what the user approved: they are refused before
//! the tool runs.

use rmcp::model::{CallToolRequestParams, Tool};

/// Why `tool` can't be called with these arguments, if one would be dropped in silence.
pub fn misread(tool: &Tool, request: &CallToolRequestParams) -> Option<String> {
    unlisted(tool, request).or_else(|| emptied(request))
}

/// Refuses a `null` in an edit, where it could mean "empty it" but reads as "leave it".
fn emptied(request: &CallToolRequestParams) -> Option<String> {
    let edits = request.name.starts_with("change_edit_");
    let (name, _) = request.arguments.iter().flatten().find(|(_, value)| edits && value.is_null())?;
    Some(format!("`{name}` is null, so nothing was done. To empty it name it in `clear`; to keep it leave it out"))
}

/// Refuses an argument that `tool` doesn't have. serde would drop it in silence, so the user could
/// approve an end date that a misspelled name then left out.
fn unlisted(tool: &Tool, request: &CallToolRequestParams) -> Option<String> {
    let listed = tool.input_schema.get("properties").and_then(|properties| properties.as_object());
    let mut given = request.arguments.iter().flat_map(|arguments| arguments.keys());
    let unknown = given.find(|name| !listed.is_some_and(|listed| listed.contains_key(*name)))?;
    let has: Vec<&str> = listed.into_iter().flat_map(|listed| listed.keys()).map(String::as_str).collect();
    Some(format!("{} has no argument `{unknown}`, so nothing was done. It has: {}", tool.name, has.join(", ")))
}
