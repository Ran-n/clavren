/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 12:43:20.134540
+ Revised: 	2026/12/29 12:43:20.134540
*/

//! The tools that change products.

use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::{tool, tool_router};
use serde_json::json;
use ureq::http::Method;

use super::inputs::products::{NewProduct, ProductDeletion, ProductEdit, ProductLogo};
use super::outputs::{CreatedProduct, Done};
use super::{asks_the_user, done};
use crate::api::ApiFailure;
use crate::asking::{asked_to_change, product_id};
use crate::inputs::parse_id;
use crate::outputs::{Product, Usage};
use crate::tools::Clavren;

/// An SVG logo's size on the server.
const MAX_LOGO: u64 = 64 * 1024;

#[tool_router(router = products_router, vis = "pub(super)")]
impl Clavren {
    #[tool(
        description = "Create a product (an application that Clavren licenses). Its code must be the one built into the application. It starts with a test licence unless told otherwise; keys_hand_over gives the user its key.",
        annotations(title = "Create a product", read_only_hint = false, destructive_hint = false, open_world_hint = false),
        meta = asks_the_user()
    )]
    async fn change_create_product(
        &self,
        Parameters(request): Parameters<NewProduct>,
    ) -> Result<Json<CreatedProduct>, String> {
        asked_to_change("change_create_product", request.explanation.clone(), |api| {
            api.send(Method::POST, "/products", &request.body())
        })
        .await
    }

    #[tool(
        description = "Change a product: its name, texts, price, trial, offline limit, whether it is active, takes applications or sells online. Fields left out stay as they are.",
        annotations(title = "Change a product", read_only_hint = false, destructive_hint = true, open_world_hint = false),
        meta = asks_the_user()
    )]
    async fn change_edit_product(&self, Parameters(request): Parameters<ProductEdit>) -> Result<Json<Product>, String> {
        asked_to_change("change_edit_product", request.explanation.clone(), |api| {
            let id = product_id(api, &request.product)?;
            api.send(Method::PATCH, &format!("/products/{id}"), &request.body()?)
        })
        .await
    }

    #[tool(
        description = "Set a product's logo from an SVG file on this computer, or remove it.",
        annotations(title = "Change a product's logo", read_only_hint = false, destructive_hint = true, open_world_hint = false),
        meta = asks_the_user()
    )]
    async fn change_product_logo(&self, Parameters(request): Parameters<ProductLogo>) -> Result<Json<Product>, String> {
        asked_to_change("change_product_logo", request.explanation, move |api| {
            if request.svg_file.is_some() == request.remove {
                return Err(ApiFailure::BadInput("give either svg_file or remove".into()));
            }
            let svg = request.svg_file.as_deref().map(read_svg).transpose()?;
            let path = format!("/products/{}/logo", product_id(api, &request.product)?);
            match svg {
                Some(svg) => api.send(Method::PUT, &path, &json!({ "svg": svg })),
                None => api.send(Method::DELETE, &path, &json!({})),
            }
        })
        .await
    }

    #[tool(
        description = "Delete a product with every licence it has, their keys and activations: computers using them lock at their next check. It can't be undone. To only stop new keys, make it inactive with change_edit_product instead. Call read_product first and tell the user how many licences go.",
        annotations(title = "Delete a product and its licences", read_only_hint = false, destructive_hint = true, open_world_hint = false),
        meta = asks_the_user()
    )]
    async fn change_delete_product(
        &self,
        Parameters(request): Parameters<ProductDeletion>,
    ) -> Result<Json<Done>, String> {
        asked_to_change("change_delete_product", request.explanation, move |api| {
            if parse_id(&request.product).is_ok() {
                return Err(ApiFailure::BadInput("name the product by its code: the user can't read an ID".into()));
            }
            let id = product_id(api, &request.product)?;
            let usage: Usage = api.get(&format!("/products/{id}/usage"), &vec![])?;
            if usage.licences != request.licences_lost {
                return Err(ApiFailure::BadInput(format!(
                    "it has {} licences ({} in use), not {}: tell the user before anything is deleted",
                    usage.licences, usage.in_use, request.licences_lost
                )));
            }
            done(api, Method::DELETE, &format!("/products/{id}"), &json!({}))
        })
        .await
    }
}

/// The text of the SVG file at `path`. Another kind of file is refused here, so its text goes nowhere.
fn read_svg(path: &str) -> Result<String, ApiFailure> {
    let bad = |why: String| ApiFailure::BadInput(format!("the logo's file can't be used: {why}"));
    if !path.to_ascii_lowercase().ends_with(".svg") {
        return Err(bad("it has to be an .svg".into()));
    }
    let size = std::fs::metadata(path).map_err(|error| bad(error.to_string()))?.len();
    if size > MAX_LOGO {
        return Err(bad(format!("it has {size} bytes, more than {MAX_LOGO}")));
    }
    std::fs::read_to_string(path).map_err(|error| bad(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_small_svg_is_read_as_a_logo() {
        let folder = tempfile::tempdir().unwrap();
        let file = |name: &str, bytes: &[u8]| {
            let path = folder.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            path.display().to_string()
        };
        assert_eq!(read_svg(&file("logo.SVG", b"<svg/>")).unwrap(), "<svg/>");
        for (path, part) in [
            (file("secrets.txt", b"x"), "has to be an .svg"),
            (file("big.svg", &[b' '; 64 * 1024 + 1]), "more than"),
            (file("binary.svg", &[0xff, 0xfe]), "can't be used"),
            ("missing.svg".into(), "can't be used"),
        ] {
            assert!(read_svg(&path).unwrap_err().to_string().contains(part), "{path}");
        }
    }
}
