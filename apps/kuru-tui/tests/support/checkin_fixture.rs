//! A real authorized conversation with one completed private receipt and
//! no OS registration, account secret or running project.
use anyhow::{Result, bail};
use kuru_gateway::{
    Access, Address, Audience, Book, Channel, Conversation, Decision, DeliveryWindow, Installation,
    Workspace,
    checkins::{Block, Checkins, Outcome},
};
use kuru_memory::project::Project;
use kuru_platform::fs::Directory;
use std::{
    io::Write,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

pub(super) async fn seed(data: &Path, root: &Path) -> Result<Uuid> {
    seed_with_session(data, root, None).await
}

pub(super) async fn seed_with_session(data: &Path, root: &Path, due: Option<Uuid>) -> Result<Uuid> {
    let address = Address {
        installation: Installation {
            channel: Channel::Telegram,
            id: "17".into(),
        },
        sender: "90".into(),
        conversation: Conversation {
            audience: Audience::Direct,
            room: "90".into(),
            thread: None,
        },
    };
    seed_at(data, root, due, address).await
}

pub(super) async fn seed_at(
    data: &Path,
    root: &Path,
    due: Option<Uuid>,
    address: Address,
) -> Result<Uuid> {
    let project = Project::from_cwd(root).await?;
    let workspace = Workspace {
        root: project.workspace().to_owned(),
        identity: project.workspace_root().identity().to_bytes(),
        scope: project.scope(),
    };
    let mut book = Book::empty();
    let Decision::Invite(code) = book.receive(&address, true, Uuid::new_v4(), 1, 1)? else {
        bail!("missing fixture invitation")
    };
    book.pair(code, 2, workspace, Access::default())?;
    let Decision::Inform(disclosure) = book.receive(&address, true, Uuid::new_v4(), 3, 3)? else {
        bail!("missing fixture notice")
    };
    let target = book.acknowledge(&disclosure)?;
    let target = book.record_fresh(&target, due.unwrap_or_else(Uuid::new_v4))?;
    let mut policy = Checkins::empty();
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let id = policy.enable(
        &book,
        target.binding_id(),
        "FAKE_PRIVATE purpose".into(),
        1_440,
        now - if due.is_some() {
            3 * 86_400 + 120
        } else {
            86_400
        },
    )?;
    let dir = Directory::ensure_private(&data.join("gateway"))?;
    if due.is_none() {
        let event = policy.reserve(&book, id, now)?.unwrap().event;
        policy.finish(event, Outcome::Blocked(Block::Permission))?;
        let receipt = policy.active().unwrap().clone();
        policy.retire(&receipt)?;
        dir.create_new("checkin-00000000000000000001.json".as_ref())?
            .write_all(&receipt.encode()?)?;
    }
    for (name, bytes) in [
        ("access.json", book.encode()?),
        ("deliveries.json", DeliveryWindow::empty().encode()?),
        ("checkins.json", policy.encode()?),
    ] {
        dir.create_new(name.as_ref())?.write_all(&bytes)?;
    }
    Ok(target.binding_id())
}

pub(super) fn policy(data: &Path) -> Result<Checkins> {
    Checkins::decode(&std::fs::read(data.join("gateway/checkins.json"))?)
}
