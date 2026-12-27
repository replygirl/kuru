//! Linux subscription and gateway access must never request an interactive unlock.
//! Use Secret Service's encrypted get/set calls directly. Its higher-level
//! search, create and delete helpers can themselves execute a returned prompt.
use std::{collections::HashMap, io::ErrorKind, time::Duration};

use secret_service::{EncryptionType, SecretService};
use zbus::{
    Connection, Dict, OwnedObjectPath, OwnedVariant, Proxy, Variant, connection::Builder,
    fdo::DBusProxy, names::BusName,
};
use zeroize::Zeroizing;

use super::{
    NativeSecretAccount as Account, NativeSecretError as Error, NativeSecretErrorKind as Kind,
    NativeSecretGeneration as Generation, Service,
};

const NAME: &str = "org.freedesktop.secrets";
const SERVICE: &str = "org.freedesktop.Secret.Service";
const COLLECTION: &str = "org.freedesktop.Secret.Collection";
const ROOT: &str = "/org/freedesktop/secrets";
// A single D-Bus method has no progress signal before its reply.
// A stalled bus fails as unavailable and never elects the file fallback.
const REPLY_WAIT: Duration = Duration::from_secs(30);

pub(super) struct Desktop {
    usage: Service,
    bus: Connection,
    encrypted: SecretService<'static>,
}

// Only a missing default socket proves the host has no bus. A configured
// address or an I/O failure after connecting cannot authorize file storage.
fn missing_default_bus(error: &zbus::Error, configured: bool) -> bool {
    !configured
        && matches!(error, zbus::Error::Connection(cause, _) if cause.kind() == ErrorKind::NotFound)
}

impl Desktop {
    pub(super) async fn open(usage: Service) -> Result<Option<Box<Self>>, Error> {
        let configured = std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some();
        let bus = match Builder::session().method_timeout(REPLY_WAIT).build().await {
            Ok(bus) => bus,
            Err(error) if missing_default_bus(&error, configured) => return Ok(None),
            Err(error) => return Err(map_bus(error)),
        };
        let daemon = DBusProxy::new(&bus).await.map_err(map_bus)?;
        let name = BusName::try_from(NAME).map_err(|_| Error::new(Kind::Unavailable))?;
        if !daemon.name_has_owner(name).await.map_err(map_daemon)?
            && !daemon
                .list_activatable_names()
                .await
                .map_err(map_daemon)?
                .iter()
                .any(|item| item.as_str() == NAME)
        {
            return Ok(None);
        }
        drop(daemon);
        let encrypted = SecretService::connect_with_existing(EncryptionType::Dh, bus.clone())
            .await
            .map_err(map_service)?;
        let desktop = Box::new(Self {
            usage,
            bus,
            encrypted,
        });
        desktop.unlocked_collection().await?;
        Ok(Some(desktop))
    }

    async fn service(&self) -> Result<Proxy<'_>, Error> {
        Proxy::new(&self.bus, NAME, ROOT, SERVICE)
            .await
            .map_err(map_bus)
    }

    async fn unlocked_collection(&self) -> Result<OwnedObjectPath, Error> {
        let collection: OwnedObjectPath = self
            .service()
            .await?
            .call("ReadAlias", &("default",))
            .await
            .map_err(map_bus)?;
        if collection.as_str() == "/" {
            // A running service with a missing login collection can be
            // temporarily unconfigured. The service is still present.
            return Err(Error::new(Kind::Unavailable));
        }
        let locked: bool = Proxy::new(&self.bus, NAME, &*collection, COLLECTION)
            .await
            .map_err(map_bus)?
            .get_property("Locked")
            .await
            .map_err(map_bus)?;
        if locked {
            return Err(Error::new(Kind::Locked));
        }
        Ok(collection)
    }

    async fn lookup(&self, account: &Account) -> Result<Option<OwnedObjectPath>, Error> {
        self.unlocked_collection().await?;
        let (mut found, locked): (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) = self
            .service()
            .await?
            .call("SearchItems", &(attributes(self.usage, account),))
            .await
            .map_err(map_bus)?;
        check_matches(found.len(), locked.len())?;
        Ok(found.pop())
    }

    async fn value(&self, path: OwnedObjectPath) -> Result<Vec<u8>, Error> {
        self.encrypted
            .get_item_by_path(path)
            .await
            .map_err(map_service)?
            .get_secret()
            .await
            .map_err(map_service)
    }

    pub(super) async fn get(&self, account: &Account) -> Result<Vec<u8>, Error> {
        let path = self
            .lookup(account)
            .await?
            .ok_or_else(|| Error::new(Kind::NotFound))?;
        let bytes = self.value(path).await?;
        if bytes == reservation(self.usage, account) {
            // No payload was published. Existing bindings still require
            // their complete generation and reject any missing item.
            return Err(Error::new(Kind::NotFound));
        }
        Ok(bytes)
    }

    // CreateItem may return a prompt. Never execute it. Its plain session
    // carries only a public reservation, so no token or generation is sent
    // until the item is checked and SetSecret can use the encrypted session.
    async fn reserve(&self, account: &Account) -> Result<OwnedObjectPath, Error> {
        let collection = self.unlocked_collection().await?;
        let (_, session): (OwnedVariant, OwnedObjectPath) = self
            .service()
            .await?
            .call("OpenSession", &("plain", Variant::from("")))
            .await
            .map_err(map_bus)?;
        let attrs: Dict<'_, '_> = attributes(self.usage, account).into();
        let properties = HashMap::from([
            (
                "org.freedesktop.Secret.Item.Label",
                Variant::from(if self.usage.is_gateway() {
                    "Kuru messaging"
                } else {
                    "Kuru ChatGPT"
                }),
            ),
            (
                "org.freedesktop.Secret.Item.Attributes",
                Variant::from(attrs),
            ),
        ]);
        let placeholder = (
            &*session,
            Vec::<u8>::new(),
            reservation(self.usage, account),
            "application/octet-stream",
        );
        let result = Proxy::new(&self.bus, NAME, collection, COLLECTION)
            .await
            .map_err(map_bus)?
            .call("CreateItem", &(properties, placeholder, false))
            .await;
        Proxy::new(&self.bus, NAME, session, "org.freedesktop.Secret.Session")
            .await
            .map_err(map_bus)?
            .call::<_, _, ()>("Close", &())
            .await
            .map_err(map_bus)?;
        let (path, prompt): (OwnedObjectPath, OwnedObjectPath) = result.map_err(map_bus)?;
        no_prompt(&prompt)?;
        if path.as_str() == "/" || self.lookup(account).await?.as_ref() != Some(&path) {
            return Err(Error::new(Kind::Stale));
        }
        Ok(path)
    }

    pub(super) async fn set(
        &self,
        account: &Account,
        previous: Option<Generation>,
        bytes: &[u8],
    ) -> Result<(), Error> {
        let path = match self.lookup(account).await? {
            Some(path) => path,
            None if previous.is_none() => self.reserve(account).await?,
            None => return Err(Error::new(Kind::Stale)),
        };
        let current = Zeroizing::new(self.value(path.clone()).await?);
        check_previous(self.usage, account, previous, &current)?;
        self.encrypted
            .get_item_by_path(path)
            .await
            .map_err(map_service)?
            .set_secret(bytes, "application/octet-stream")
            .await
            .map_err(map_service)
    }

    pub(super) async fn delete(
        &self,
        account: &Account,
        previous: Generation,
    ) -> Result<(), Error> {
        let path = self
            .lookup(account)
            .await?
            .ok_or_else(|| Error::new(Kind::Stale))?;
        let current = Zeroizing::new(self.value(path.clone()).await?);
        check_previous(self.usage, account, Some(previous), &current)?;
        let prompt: OwnedObjectPath =
            Proxy::new(&self.bus, NAME, path, "org.freedesktop.Secret.Item")
                .await
                .map_err(map_bus)?
                .call("Delete", &())
                .await
                .map_err(map_bus)?;
        no_prompt(&prompt)
    }
}

fn attributes(usage: Service, account: &Account) -> HashMap<&str, &str> {
    HashMap::from([("service", usage.name()), ("username", account.as_str())])
}

fn reservation(usage: Service, account: &Account) -> Vec<u8> {
    format!("{}:reserved:{}", usage.name(), account.as_str()).into_bytes()
}

fn check_previous(
    usage: Service,
    account: &Account,
    expected: Option<Generation>,
    bytes: &[u8],
) -> Result<(), Error> {
    let actual = if bytes == reservation(usage, account) {
        None
    } else {
        Some(usage.decode(bytes)?.generation())
    };
    if actual != expected {
        return Err(Error::new(Kind::Stale));
    }
    Ok(())
}

fn no_prompt(path: &OwnedObjectPath) -> Result<(), Error> {
    if path.as_str() == "/" {
        return Ok(());
    }
    Err(Error::new(Kind::Denied))
}

fn map_service(error: secret_service::Error) -> Error {
    match error {
        secret_service::Error::Zbus(error) => map_bus(error),
        secret_service::Error::ZbusFdo(error) => map_daemon(error),
        secret_service::Error::Locked => Error::new(Kind::Locked),
        secret_service::Error::Prompt => Error::new(Kind::Denied),
        _ => Error::new(Kind::Unavailable),
    }
}

fn check_matches(found: usize, locked: usize) -> Result<(), Error> {
    match (found, locked) {
        (0 | 1, 0) => Ok(()),
        (_, 0) => Err(Error::new(Kind::Corrupt)),
        _ => Err(Error::new(Kind::Locked)),
    }
}

fn map_daemon(error: zbus::fdo::Error) -> Error {
    Error::new(match error {
        zbus::fdo::Error::AccessDenied(_) | zbus::fdo::Error::AuthFailed(_) => Kind::Denied,
        _ => Kind::Unavailable,
    })
}

fn map_bus(error: zbus::Error) -> Error {
    match error {
        zbus::Error::FDO(cause) => map_daemon(*cause),
        zbus::Error::MethodError(name, _, _) => Error::new(match name.as_str() {
            "org.freedesktop.Secret.Error.IsLocked" => Kind::Locked,
            "org.freedesktop.DBus.Error.AccessDenied" | "org.freedesktop.DBus.Error.AuthFailed" => {
                Kind::Denied
            }
            _ => Kind::Unavailable,
        }),
        _ => Error::new(Kind::Unavailable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_missing_default_socket_indicates_an_absent_bus() {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let path = dir.path().join("bus");
        let connect = || {
            let address = format!("unix:path={}", path.display());
            zbus::block_on(Builder::address(address.as_str()).build()).unwrap_err()
        };
        let missing = connect();
        assert!(missing_default_bus(&missing, false));
        assert!(!missing_default_bus(&missing, true));
        std::fs::write(&path, []).unwrap();
        assert!(!missing_default_bus(&connect(), false));
        let later = zbus::Error::InputOutput(std::io::Error::from(ErrorKind::NotFound).into());
        assert!(!missing_default_bus(&later, false));
    }

    #[test]
    fn a_busy_or_inaccessible_service_cannot_authorize_fallback_or_unlock() {
        assert!(check_matches(0, 0).is_ok());
        assert!(check_matches(1, 0).is_ok());
        assert_eq!(check_matches(2, 0).unwrap_err().kind(), Kind::Corrupt);
        assert_eq!(check_matches(1, 1).unwrap_err().kind(), Kind::Locked);
        let denied = map_daemon(zbus::fdo::Error::AccessDenied("private account".into()));
        assert_eq!(denied.kind(), Kind::Denied);
        assert!(!format!("{denied} {denied:?}").contains("private account"));
        assert_eq!(
            map_daemon(zbus::fdo::Error::NoReply("delayed".into())).kind(),
            Kind::Unavailable
        );
    }
    #[cfg(feature = "test-support")]
    #[test]
    fn a_fixture_cannot_address_or_accept_a_production_item() {
        let account = Account::from_digest([27; 32]);
        let (fixture, production) = (Service::FixtureSubscription, Service::Subscription);
        assert_eq!(
            attributes(production, &account)["service"],
            "io.kuru.chatgpt"
        );
        assert_ne!(
            attributes(fixture, &account),
            attributes(production, &account)
        );
        let held = reservation(fixture, &account);
        assert!(check_previous(fixture, &account, None, &held).is_ok());
        assert!(check_previous(production, &account, None, &held).is_err());
    }

    #[test]
    fn gateway_uses_its_own_lookup_reservation_and_generation() {
        let account = Account::from_digest([27; 32]);
        let service = Service::Gateway;
        let other = Service::Subscription;
        assert_eq!(attributes(service, &account)["service"], service.name());
        assert_ne!(attributes(service, &account), attributes(other, &account));
        let placeholder = reservation(service, &account);
        assert!(check_previous(service, &account, None, &placeholder).is_ok());
        assert!(check_previous(other, &account, None, &placeholder).is_err());
        let generation = Generation::new([3; 16]).unwrap();
        let record = super::super::NativeSecretRecord::new(generation, vec![7; 32]).unwrap();
        let bytes = service.encode(&record).unwrap();
        assert!(check_previous(service, &account, Some(generation), &bytes).is_ok());
        assert_eq!(
            check_previous(other, &account, Some(generation), &bytes)
                .unwrap_err()
                .kind(),
            Kind::Corrupt
        );
    }

    #[test]
    fn never_replaces_a_racing_creation_or_replays_a_missing_generation() {
        let account = Account::from_digest([17; 32]);
        let other = Account::from_digest([22; 32]);
        let first = Generation::new([1; 16]).unwrap();
        let second = Generation::new([2; 16]).unwrap();
        let current = Service::Subscription
            .encode(&super::super::NativeSecretRecord::new(first, vec![7; 32]).unwrap())
            .unwrap();
        let empty = reservation(Service::Subscription, &account);
        assert!(check_previous(Service::Subscription, &account, None, &empty).is_ok());
        assert!(check_previous(Service::Subscription, &account, Some(first), &current).is_ok());
        for invalid in [
            reservation(Service::Subscription, &other),
            vec![],
            vec![1; 25],
        ] {
            assert_eq!(
                check_previous(Service::Subscription, &account, None, &invalid)
                    .unwrap_err()
                    .kind(),
                Kind::Corrupt
            );
        }
        for (previous, bytes) in [
            (Some(first), &empty),
            (None, &current),
            (Some(second), &current),
        ] {
            assert_eq!(
                check_previous(Service::Subscription, &account, previous, bytes)
                    .unwrap_err()
                    .kind(),
                Kind::Stale
            );
        }
        assert!(no_prompt(&OwnedObjectPath::try_from("/").unwrap()).is_ok());
        let prompt = OwnedObjectPath::try_from("/private/prompt").unwrap();
        assert_eq!(no_prompt(&prompt).unwrap_err().kind(), Kind::Denied);
        assert_eq!(
            map_service(secret_service::Error::Locked).kind(),
            Kind::Locked
        );
        assert_eq!(
            map_service(secret_service::Error::Prompt).kind(),
            Kind::Denied
        );
    }
}
