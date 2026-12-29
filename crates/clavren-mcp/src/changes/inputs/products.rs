/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 12:43:20.245655
+ Revised: 	2026/12/29 17:38:20.197826
*/

//! What the tools that change products are told.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{Fields, Money, clearable};
use crate::api::ApiFailure;

clearable!(ProductField {
    Description => "description",
    KeyInstructions => "key_instructions",
    KeyInstructionsGl => "key_instructions_gl",
    KeyInstructionsEs => "key_instructions_es",
    WebsiteUrl => "website_url",
    TrialMinutes => "trial_minutes",
    Price => "price"
});

/// What a new product and an edited one share.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ProductFields {
    /// What the application calls itself to Clavren, such as `my-app`. It can't change once the
    /// product has licences.
    pub code: Option<String>,
    pub description: Option<String>,
    /// The message the seller sends with a key; `{key}`, `{product_name}` and
    /// `{customer_name}` are filled in, and any other `{word}` is refused.
    pub message_template: Option<String>,
    /// Whether its keys work and can be issued.
    pub is_active: Option<bool>,
    /// Whether people can apply for a licence on its page.
    pub accepts_applications: Option<bool>,
    /// What its page says about getting a key, in English; also shown to visitors whose language
    /// has no text of its own.
    pub key_instructions: Option<String>,
    /// The same in Galician.
    pub key_instructions_gl: Option<String>,
    /// The same in Spanish.
    pub key_instructions_es: Option<String>,
    pub website_url: Option<String>,
    /// How many days it works without a check, 2 to 3650.
    pub offline_days: Option<u32>,
    /// How long it may be tried without a key, in minutes of use, 1 to 60000.
    pub trial_minutes: Option<u32>,
    /// The price per key.
    pub price: Option<Money>,
}

impl ProductFields {
    fn fields(self) -> Fields {
        Fields::default()
            .set("code", self.code)
            .set("description", self.description)
            .set("message_template", self.message_template)
            .set("is_active", self.is_active)
            .set("accepts_applications", self.accepts_applications)
            .set("key_instructions", self.key_instructions)
            .set("key_instructions_gl", self.key_instructions_gl)
            .set("key_instructions_es", self.key_instructions_es)
            .set("website_url", self.website_url)
            .set("offline_days", self.offline_days)
            .set("trial_minutes", self.trial_minutes)
            .set("price", self.price.as_ref().map(Money::body))
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct NewProduct {
    /// One plain sentence for the user, who approves this: what will change, by names, not IDs.
    pub explanation: String,
    pub name: String,
    #[serde(flatten)]
    pub fields: ProductFields,
    /// Whether it starts with a test licence, for trying the application; `true` when left out.
    pub test_licence: Option<bool>,
}

impl NewProduct {
    pub fn body(self) -> Value {
        self.fields.fields().set("name", Some(self.name)).set("test_licence", self.test_licence).body()
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ProductEdit {
    /// One plain sentence for the user, who approves this: what will change, by names, not IDs.
    pub explanation: String,
    /// The product's code (such as `my-app`) or its ID.
    pub product: String,
    /// Its new name.
    pub name: Option<String>,
    /// Whether its keys can be bought online.
    pub sells_online: Option<bool>,
    #[serde(flatten)]
    pub fields: ProductFields,
    /// Fields to empty.
    #[serde(default)]
    pub clear: Vec<ProductField>,
}

impl ProductEdit {
    pub fn body(self) -> Result<Value, ApiFailure> {
        let fields = self.fields.fields().set("name", self.name).set("sells_online", self.sells_online);
        fields.clear(self.clear.into_iter().map(ProductField::name))?.edit()
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ProductLogo {
    /// One plain sentence for the user, who approves this: what will change, by names, not IDs.
    pub explanation: String,
    /// The product's code (such as `my-app`) or its ID.
    pub product: String,
    /// The path of an SVG file on this computer, up to 64 KiB. Either this or `remove`.
    pub svg_file: Option<String>,
    /// `true` removes the logo it has.
    #[serde(default)]
    pub remove: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ProductDeletion {
    /// One plain sentence for the user, who approves this: what will be lost, by names, not IDs.
    pub explanation: String,
    /// The product's code, such as `my-app`. An ID is refused: it says nothing to the user.
    pub product: String,
    /// How many licences go with it, as `read_product` just said. Another number is refused.
    pub licences_lost: i64,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::changes::inputs::told;

    #[test]
    fn an_edit_sends_only_what_it_changes() {
        let edit = |value: Value| serde_json::from_value::<ProductEdit>(value).unwrap().body();
        let asked = json!({ "explanation": "x", "product": "my-app", "trial_minutes": 60, "clear": ["price"] });
        assert_eq!(edit(asked).unwrap(), json!({ "trial_minutes": 60, "price": null }));
        assert!(told(edit(json!({ "explanation": "x", "product": "my-app" }))).contains("nothing to change"));
        let both = json!({ "explanation": "x", "product": "p", "trial_minutes": 1, "clear": ["trial_minutes"] });
        assert!(told(edit(both)).contains("both set and cleared"));
        let texts = json!({ "explanation": "x", "product": "p", "key_instructions_gl": "Pídea",
            "clear": ["key_instructions_es"] });
        assert_eq!(edit(texts).unwrap(), json!({ "key_instructions_gl": "Pídea", "key_instructions_es": null }));
    }
}
