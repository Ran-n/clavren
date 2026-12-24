// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:49.122062
//+ Revised: 	2026/11/22 00:10:49.122062
// -----------------------------------------------------------------------------

//! The checks a saved preferences document must pass before it is stored: the version, the
//! dashboard paths and tables, the sizes and the absence of licence keys.

use clavren_protocol::licence_key::LicenceKey;

use super::{IssueDraft, MAX_COLUMNS, MAX_FILTERS, MAX_TEXT, PAGE_SIZES, Preferences, TABLES, Table, VERSION};
use crate::http::error::ApiError;

impl IssueDraft {
    fn check(&self, table: &str) -> Result<(), ApiError> {
        if table != "licences" {
            return Err(ApiError::invalid_request(format!("{table}: only the licences table has an issue panel")));
        }
        let most = crate::licences::MAX_BATCH;
        if self.quantity.is_some_and(|quantity| !(1..=most).contains(&(quantity as usize))) {
            return Err(ApiError::invalid_request(format!("{table}: issue.quantity must be between 1 and {most}")));
        }
        let notes = self.notes.as_deref().unwrap_or_default();
        if notes.chars().count() > crate::licences::MAX_NOTES {
            let most = crate::licences::MAX_NOTES;
            return Err(ApiError::invalid_request(format!("{table}: issue.notes is longer than {most} characters")));
        }
        if LicenceKey::parse(notes).is_some() || notes.split_whitespace().any(|word| LicenceKey::parse(word).is_some())
        {
            return Err(ApiError::invalid_request("licence keys are never saved in preferences"));
        }
        Ok(())
    }
}

impl Preferences {
    pub fn check(&self) -> Result<(), ApiError> {
        if self.version != VERSION {
            return Err(ApiError::invalid_request(format!("preferences must be version {VERSION}")));
        }
        if self.last_page.as_deref().is_some_and(|page| !page.starts_with('/') || page.len() > MAX_TEXT) {
            return Err(ApiError::invalid_request("last_page must be a dashboard path"));
        }
        for (name, table) in &self.tables {
            if !TABLES.contains(&name.as_str()) {
                return Err(ApiError::invalid_request(format!("{name} isn't a dashboard table")));
            }
            table.check(name)?;
        }
        Ok(())
    }
}

impl Table {
    fn check(&self, name: &str) -> Result<(), ApiError> {
        if self.has_long_text() {
            return Err(ApiError::invalid_request(format!(
                "{name}: a remembered value is longer than {MAX_TEXT} characters"
            )));
        }
        if self.filters.len() > MAX_FILTERS || self.columns.as_ref().is_some_and(|columns| columns.len() > MAX_COLUMNS)
        {
            return Err(ApiError::invalid_request(format!("{name}: too many filters or columns")));
        }
        if self.page_size.is_some_and(|size| !PAGE_SIZES.contains(&size)) {
            let (least, most) = (PAGE_SIZES.start(), PAGE_SIZES.end());
            return Err(ApiError::invalid_request(format!("{name}: page_size must be between {least} and {most}")));
        }
        if let Some(issue) = &self.issue {
            issue.check(name)?;
        }
        if self.holds_licence_key() {
            return Err(ApiError::invalid_request("licence keys are never saved in preferences"));
        }
        Ok(())
    }

    /// Whether a remembered text (or a column name) is longer than the limit.
    fn has_long_text(&self) -> bool {
        let texts = self.filters.iter().flat_map(|(key, value)| [key, value]).chain(&self.search).chain(&self.order);
        let columns = self.columns.iter().flatten();
        texts.chain(columns).any(|text| text.chars().count() > MAX_TEXT)
    }

    /// Whether a search or filter value is a licence key, which is never saved.
    fn holds_licence_key(&self) -> bool {
        self.search.iter().chain(self.filters.values()).any(|text| LicenceKey::parse(text).is_some())
    }
}
