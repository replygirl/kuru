use super::*;

async fn update(inbox: &mut TelegramInbox, offset: u64) -> Box<Update> {
    let TelegramPoll::Update(row) = inbox.next().await.unwrap() else {
        panic!("expected update at {offset}")
    };
    assert_eq!(row.next_offset, offset);
    row
}

fn offsets(f: &Fixture) -> Vec<u64> {
    f.calls()
        .into_iter()
        .map(|call| {
            assert_eq!(call.method, "getUpdates");
            call.json()["offset"].as_u64().unwrap()
        })
        .collect()
}

#[tokio::test]
async fn an_answer_does_not_acknowledge_the_unfinished_request() {
    let f = Fixture::start().await;
    let mut inbox = TelegramInbox::new(Arc::new(f.connect().await));
    f.ok(json!([text(87), text(88)]));
    update(&mut inbox, 88).await;
    inbox.settle(88).unwrap();
    update(&mut inbox, 89).await;
    f.ok(json!([text(88)]));
    assert!(matches!(inbox.next().await.unwrap(), TelegramPoll::Idle));

    let mut bad = text(89);
    bad["message"]["message_id"] = json!(0);
    let mut page = vec![text(88), bad, json!({"update_id":90,"edited_message":{}})];
    f.ok(json!(page));
    assert!(matches!(
        update(&mut inbox, 90).await.message,
        Err(Issue::Invalid)
    ));
    assert_eq!(inbox.settle(89), Err(Issue::Invalid));
    assert!(matches!(inbox.next().await, Err(Issue::Invalid)));
    inbox.settle(90).unwrap();
    assert!(matches!(update(&mut inbox, 91).await.message, Ok(None)));
    inbox.settle(91).unwrap();

    let mut answer = text(91);
    answer["message"]["text"] = json!("@KuruBot kuru deny fixture");
    page.push(answer);
    f.ok(json!(page));
    let message = update(&mut inbox, 92).await.message.unwrap().unwrap();
    assert!(matches!(message.body,Body::Text(s) if s=="kuru deny fixture"));
    inbox.settle(92).unwrap();
    assert_eq!(inbox.settle(92), Err(Issue::Invalid));
    assert_eq!(offsets(&f), [0, 88, 88, 88]);

    inbox.settle(89).unwrap();
    f.ok(json!([]));
    assert!(matches!(inbox.next().await.unwrap(), TelegramPoll::Idle));
    // After a quiet week Telegram may choose a lower random update id.
    f.ok(json!([text(2)]));
    update(&mut inbox, 3).await;
    assert_eq!(offsets(&f), [92, 0]);
}

#[tokio::test]
async fn transport_failure_preserves_progress_but_restart_replays_from_zero() {
    let f = Fixture::start().await;
    let bot = Arc::new(f.connect().await);
    let mut inbox = TelegramInbox::new(Arc::clone(&bot));
    f.ok(json!([text(300)]));
    update(&mut inbox, 301).await;
    inbox.settle(301).unwrap();
    f.body(503, json!({"ok":false}));
    assert!(inbox.next().await.is_err());
    f.ok(json!([text(302)]));
    let first = update(&mut inbox, 303).await.message.unwrap().unwrap();
    drop(inbox);
    let mut restarted = TelegramInbox::new(bot);
    f.ok(json!([text(302)]));
    let second = update(&mut restarted, 303).await.message.unwrap().unwrap();
    assert_eq!(first.id, second.id);
    assert_eq!(offsets(&f), [0, 301, 301, 0]);
}

#[tokio::test]
async fn full_or_replaced_prefix_pauses_until_resolution() {
    let f = Fixture::start().await;
    let mut inbox = TelegramInbox::new(Arc::new(f.connect().await));
    f.ok(json!((60..68).map(text).collect::<Vec<_>>()));
    update(&mut inbox, 61).await;
    for offset in 62..=68 {
        update(&mut inbox, offset).await;
        inbox.settle(offset).unwrap();
    }
    assert!(matches!(inbox.next().await.unwrap(), TelegramPoll::Blocked));
    assert_eq!(offsets(&f), [0]);
    inbox.settle(61).unwrap();
    for changed in [json!([text(101)]), json!([])] {
        f.ok(json!([text(100)]));
        update(&mut inbox, 101).await;
        f.ok(changed);
        for _ in 0..2 {
            assert!(matches!(inbox.next().await.unwrap(), TelegramPoll::Blocked));
        }
        inbox.settle(101).unwrap();
    }
    f.ok(json!([text(1)]));
    update(&mut inbox, 2).await;
    assert_eq!(offsets(&f), [68, 68, 0, 0, 0]);
}
