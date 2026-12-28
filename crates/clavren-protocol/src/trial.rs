/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 10:41:39.011586
+ Revised: 	2026/12/28 14:23:41.401610
*/

//! Trials measured in running time: how a computer is named without saying which one it is, and
//! the signed grant that says how long its trial is. A grant is a token of its own kind (its
//! `typ` differs), so it can never pass for a licence, nor a licence token for a grant.

use ed25519_dalek::SigningKey;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::encoding;
use crate::token::{self, TokenError, TrustedKeys};

const COMPUTER_CONTEXT: &str = "clavren 2026-12-28 trial computer v1";
const GRANT_TYPE: &str = "clavren-trial+jwt";

/// What the server knows a computer by, for one product: base64url of BLAKE3 in key derivation
/// mode (context `clavren 2026-12-28 trial computer v1`) over the product code, `\n` and the
/// computer's machine ID, trimmed and in lower case. The machine ID never leaves the
/// computer, and two products' hashes of the same computer can't be matched.
pub fn computer_hash(product: &str, machine_id: &str) -> String {
    let material = format!("{product}\n{}", machine_id.trim().to_lowercase());
    encoding::encode(&blake3::derive_key(COMPUTER_CONTEXT, material.as_bytes()))
}

/// A computer's trial, in seconds of running time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrantClaims {
    /// The public address of the Clavren that issued it.
    pub iss: String,
    /// The product code.
    pub aud: String,
    /// The computer, as [`computer_hash`] names it.
    pub cmp: String,
    /// The time used, as the server counts it.
    pub used: i64,
    /// The product's trial length: the time used at which the trial is over.
    pub limit: i64,
    pub iat: i64,
    pub jti: Uuid,
}

pub fn sign_grant(claims: &GrantClaims, kid: &str, key: &SigningKey) -> String {
    token::sign_as(claims, GRANT_TYPE, kid, key)
}

/// The claims of `grant` if its signature checks out with one of `trusted` and it is for this
/// product and computer. It has no expiry: it bounds the time used, not the date, so the
/// computer's clock plays no part.
pub fn verify_grant(
    grant: &str,
    trusted: &TrustedKeys,
    product: &str,
    computer: &str,
) -> Result<GrantClaims, TokenError> {
    let claims: GrantClaims = token::verify_as(grant, GRANT_TYPE, trusted)?;
    if claims.aud != product {
        return Err(TokenError::WrongProduct);
    }
    if claims.cmp != computer {
        return Err(TokenError::WrongComputer);
    }
    Ok(claims)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::token::Claims;

    fn key() -> SigningKey {
        SigningKey::from_bytes(&[42; 32])
    }

    fn trusted() -> TrustedKeys {
        TrustedKeys::from([("v1".to_string(), key().verifying_key())])
    }

    fn grant() -> GrantClaims {
        GrantClaims {
            iss: "https://licences.example.com".into(),
            aud: "avalio-lite".into(),
            cmp: computer_hash("avalio-lite", "machine"),
            used: 60,
            limit: 7200,
            iat: 1_800_000_000,
            jti: Uuid::from_u128(3),
        }
    }

    /// Published in `docs/api.md`; made with `b3sum --derive-key`.
    #[test]
    fn test_vector() {
        assert_eq!(
            computer_hash("avalio-lite", "6F9619FF-8B86-D011-B42D-00C04FC964FF"),
            "cRXnV955Po6BSJLpWVebdCF_zKYaR_rm8s1CPzCHQyc"
        );
    }

    #[test]
    fn a_computer_has_one_name_per_product() {
        let name = computer_hash("avalio-lite", "6f9619ff-8b86-d011-b42d-00c04fc964ff");
        assert_eq!(name, computer_hash("avalio-lite", " 6F9619FF-8B86-D011-B42D-00C04FC964FF\r\n"));
        assert_ne!(name, computer_hash("other", "6f9619ff-8b86-d011-b42d-00c04fc964ff"));
        assert_ne!(name, computer_hash("avalio-lite", "6f9619ff-8b86-d011-b42d-00c04fc964fe"));
    }

    #[test]
    fn a_grant_reads_back_for_its_product_and_computer_only() {
        let (claims, signed) = (grant(), sign_grant(&grant(), "v1", &key()));
        assert_eq!(verify_grant(&signed, &trusted(), "avalio-lite", &claims.cmp), Ok(claims.clone()));
        assert_eq!(verify_grant(&signed, &trusted(), "other", &claims.cmp), Err(TokenError::WrongProduct));
        assert_eq!(verify_grant(&signed, &trusted(), "avalio-lite", "x"), Err(TokenError::WrongComputer));
        let forged = sign_grant(&claims, "v1", &SigningKey::from_bytes(&[7; 32]));
        assert_eq!(verify_grant(&forged, &trusted(), "avalio-lite", &claims.cmp), Err(TokenError::BadSignature));
    }

    /// The two kinds are signed with the same key, so only `typ` keeps them apart.
    #[test]
    fn a_grant_is_no_licence_and_a_licence_no_grant() {
        let signed = sign_grant(&grant(), "v1", &key());
        assert_eq!(token::verify(&signed, &trusted(), "avalio-lite", 0), Err(TokenError::Malformed));
        let licence = Claims {
            iss: "https://licences.example.com".into(),
            aud: "avalio-lite".into(),
            sub: Uuid::from_u128(1),
            act: Uuid::from_u128(2),
            dev: "d".into(),
            lic_exp: None,
            test: false,
            iat: 0,
            exp: i64::MAX,
            jti: Uuid::from_u128(3),
        };
        let licence = token::sign(&licence, "v1", &key());
        assert_eq!(verify_grant(&licence, &trusted(), "avalio-lite", &grant().cmp), Err(TokenError::Malformed));
    }
}
