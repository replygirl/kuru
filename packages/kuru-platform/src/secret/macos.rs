//! The Security framework's interaction setting is shared by all threads.
//! Other credential services keep the caller's setting and can run together.
use std::sync::RwLock;

use security_framework::{
    base::Error as SecurityError,
    os::macos::keychain::{SecKeychain, SecPreferencesDomain},
};

use super::{
    NativeSecretError as Error, NativeSecretErrorKind as Kind, Service, map_keyring_error,
};

static INTERACTION: RwLock<()> = RwLock::new(());

fn noninteractive<T>(run: impl FnOnce() -> Result<T, Error>) -> Result<T, Error> {
    let _exclusive = INTERACTION
        .write()
        .map_err(|_| Error::new(Kind::Unavailable))?;
    // The framework's guard re-enables interaction when dropped. Do not
    // install it if the embedding application has already disabled prompts.
    let _disabled = SecKeychain::user_interaction_allowed()
        .map_err(|e| classify(e.code()))?
        .then(SecKeychain::disable_user_interaction)
        .transpose()
        .map_err(|e| classify(e.code()))?;
    run()
}

pub(super) fn present() -> Result<bool, Error> {
    noninteractive(
        || match SecKeychain::default_for_domain(SecPreferencesDomain::User) {
            Ok(_) => Ok(true),
            Err(error) if error.code() == -25307 => Ok(false), // errSecNoDefaultKeychain
            Err(error) => Err(classify(error.code())),
        },
    )
}

pub(super) fn access<T>(
    service: Service,
    run: impl FnOnce() -> keyring_core::Result<T>,
) -> Result<T, Error> {
    if service.noninteractive() {
        return noninteractive(|| run().map_err(noninteractive_error));
    }
    let _shared = INTERACTION
        .read()
        .map_err(|_| Error::new(Kind::Unavailable))?;
    run().map_err(map_keyring_error)
}

fn noninteractive_error(error: keyring_core::Error) -> Error {
    if let keyring_core::Error::NoStorageAccess(cause) | keyring_core::Error::PlatformFailure(cause) =
        &error
        && let Some(status) = cause.downcast_ref::<SecurityError>()
    {
        return classify(status.code());
    }
    map_keyring_error(error)
}

const fn classify(status: i32) -> Error {
    Error::new(match status {
        // Interaction required: an unlock or a changed application ACL. The
        // status does not say which, so user guidance covers both.
        -25308 => Kind::Locked,
        // User cancellation, read-only/denied, owner edit or authentication failure.
        -128 | -61 | -25244 | -25292 | -25293 => Kind::Denied,
        _ => Kind::Unavailable,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subscription_checks_cannot_request_an_interactive_answer() {
        let current = || {
            access(Service::Memory, || {
                Ok(SecKeychain::user_interaction_allowed().unwrap())
            })
            .unwrap()
        };
        let prior = current();
        for service in [
            Service::Subscription,
            Service::Gateway,
            #[cfg(feature = "test-support")]
            Service::FixtureSubscription,
            #[cfg(feature = "test-support")]
            Service::FixtureGateway,
        ] {
            let failure = access(service, || {
                assert!(!SecKeychain::user_interaction_allowed().unwrap());
                Err::<(), _>(keyring_core::Error::NoEntry)
            });
            assert_eq!(failure.unwrap_err().kind(), Kind::NotFound);
            assert_eq!(current(), prior);
        }
    }

    #[test]
    fn access_statuses_are_typed_without_disclosing_desktop_details() {
        for (code, kind) in [
            (-25308, Kind::Locked),
            (-25293, Kind::Denied),
            (-25291, Kind::Unavailable),
        ] {
            let error =
                keyring_core::Error::PlatformFailure(Box::new(SecurityError::from_code(code)));
            let mapped = noninteractive_error(error);
            assert_eq!(mapped.kind(), kind);
            assert!(!mapped.to_string().contains(&code.to_string()));
        }
    }
}
