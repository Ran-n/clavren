/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/23 10:48:18.896977
+ Revised: 	2026/12/28 14:23:36.776728
*/

//! What the fake server says about the purchase it started, as the test decided it.

#![allow(dead_code)] // only the buying tests buy

use super::*;

/// Something a test does in the middle of a request.
pub type Meanwhile = Box<dyn FnOnce() + Send>;

/// The ID of every purchase the server starts.
pub const PURCHASE: Uuid = Uuid::from_u128(6);
/// The keys a paid purchase answers, as many as it has.
pub const PURCHASED_KEYS: [&str; 3] = ["BRN-2HJM-9QXT-6WCP-3RKD", "BRN-5TGB-8YHN-1VJM-4KKZ", "BRN-9XQE-7RTZ-2MPA-6WSN"];

/// How the purchase went, as the server will say.
#[derive(Debug, Clone, PartialEq)]
pub enum Sale {
    Pending,
    /// Paid, with this many of [`PURCHASED_KEYS`] (0: paid after its product was deleted).
    Paid(usize),
    Ended,
    Refunded,
    /// A status a newer server could answer.
    Newer,
    /// Gone: the secret names no purchase.
    Unknown,
}

pub fn purchase_secret() -> String {
    encoding::encode(&[8; 32])
}

impl FakeServer {
    /// Runs `meanwhile` while the next purchase is being answered.
    pub fn during_the_next_purchase(&self, meanwhile: impl FnOnce() + Send + 'static) {
        *self.meanwhile.lock().unwrap() = Some(Box::new(meanwhile));
    }

    /// The answer to the purchase paths; `None` for any other.
    pub(super) fn purchase_answer(&self, path: &str, body: &Value, now: Timestamp) -> Option<Answer> {
        match path {
            "/api/v1/purchases" => {
                assert_eq!((&body["product"], &body["method"]), (&json!(PRODUCT), &json!("card")));
                self.purchases.lock().unwrap().push(body.clone());
                let meanwhile = self.meanwhile.lock().unwrap().take();
                if let Some(meanwhile) = meanwhile {
                    meanwhile();
                }
                Some(answer(
                    201,
                    json!({
                        "purchase": PURCHASE,
                        "secret": purchase_secret(),
                        "checkout_url": format!("https://pay.example/{PURCHASE}"),
                        "server_time": now,
                    }),
                ))
            }
            "/api/v1/purchases/status" => {
                assert_eq!(body["secret"], purchase_secret());
                Some(self.purchase_status(now))
            }
            _ => None,
        }
    }

    fn purchase_status(&self, now: Timestamp) -> Answer {
        let sale = self.sale.lock().unwrap().clone();
        let (status, keys) = match sale {
            Sale::Unknown => {
                return answer(404, json!({ "error": "purchase_unknown", "message": "no", "server_time": now }));
            }
            Sale::Pending => ("pending", 0),
            Sale::Paid(count) => ("paid", count),
            Sale::Ended => ("ended", 0),
            Sale::Refunded => ("refunded", 0),
            Sale::Newer => ("charged_back", 0),
        };
        answer(
            200,
            json!({
                "purchase": PURCHASE,
                "product": PRODUCT,
                "status": status,
                "quantity": keys.max(1),
                "unit_price": { "amount": 1999, "currency": "EUR" },
                "created_at": now,
                "paid_at": if status == "paid" { json!(now) } else { Value::Null },
                "keys": &PURCHASED_KEYS[..keys],
                "server_time": now,
            }),
        )
    }
}
