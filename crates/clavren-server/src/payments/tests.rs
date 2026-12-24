// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/23 01:27:34.434261
//+ Revised: 	2026/11/23 01:27:34.434261
// -----------------------------------------------------------------------------

use std::sync::Arc;

use super::{Checkout, CheckoutPage, Opening, PaymentProvider, Payments};

struct Named(&'static str, &'static str);

impl PaymentProvider for Named {
    fn name(&self) -> &'static str {
        self.0
    }

    fn method(&self) -> &'static str {
        self.1
    }

    fn open<'a>(&'a self, checkout: &'a Checkout) -> Opening<'a> {
        let page = CheckoutPage { url: format!("https://pay.example/{}", checkout.purchase), reference: "ref".into() };
        Box::pin(async move { Ok(page) })
    }
}

fn payments(providers: &[(&'static str, &'static str)]) -> Payments {
    Payments::new(
        providers.iter().map(|(name, method)| Arc::new(Named(name, method)) as Arc<dyn PaymentProvider>).collect(),
    )
}

#[test]
fn no_provider_takes_no_method() {
    let none = Payments::default();
    assert!(none.is_empty());
    assert!(none.methods().is_empty());
    assert!(none.for_method("card").is_none());
}

#[test]
fn each_method_goes_to_its_provider() {
    let both = payments(&[("cardco", "card"), ("coinco", "bitcoin")]);
    assert_eq!(both.methods(), ["card", "bitcoin"]);
    assert_eq!(both.for_method("bitcoin").map(|provider| provider.name()), Some("coinco"));
    assert_eq!(both.named("cardco").map(|provider| provider.method()), Some("card"));
    assert!(both.for_method("cash").is_none());
}

#[test]
fn the_first_provider_of_a_method_wins() {
    let twice = payments(&[("first", "card"), ("second", "card")]);
    assert_eq!(twice.methods(), ["card"]);
    assert_eq!(twice.for_method("card").map(|provider| provider.name()), Some("first"));
}
