//! Slack Web API fixtures. A bot token can read its own installation's
//! private files. An upload ticket must never receive either token.
use super::*;

const PATH: &str = "/files-pri/T1-F3/download/image.png?signature=hello";
const UPLOAD: &str = "https://files.slack.com/upload/v1/single-use";

async fn file(peer: &mut Peer, inbox: &mut Inbox, url: &str) -> Attachment {
    let mut frame = event(1);
    let message = &mut frame["payload"]["event"];
    message["files"] =
        json!([{"id":"F3","mimetype":"image/png","url_private_download":url,"size":4}]);
    accepted(peer, frame).await;
    let Body::Attachment { file, .. } = next(inbox).await.body else {
        panic!("expected an image");
    };
    file
}

async fn thread(peer: &mut Peer, inbox: &mut Inbox) -> Address {
    let mut frame = event(3);
    frame["payload"]["event"] = json!({"type":"app_mention","user":"U2","channel":"C2","text":"<@U1> say hi","ts":"13.000003","thread_ts":"10.000500"});
    accepted(peer, frame).await;
    next(inbox).await.address
}

#[tokio::test]
async fn text_requires_the_original_channel_and_thread() {
    timeout(LIMIT,async{
        let (server,bot,mut inbox,mut peer)=ready().await;
        let address=thread(&mut peer,&mut inbox).await;
        let stamp="10.000500";
        let packet=bot.replies(&address,Uuid::new_v4(),"<@U123> hello & goodbye").unwrap().remove(0);
        for (status,body,headers,expected) in [
            (200,json!({"ok":true,"channel":"C2","ts":"14.6","message":{"thread_ts":stamp}}),"",SendOutcome::Sent),
            (200,json!({"ok":true,"channel":"C2","ts":"14.6"}),"",SendOutcome::Uncertain),
            (200,json!({"ok":true,"channel":"C7","ts":"14.6","message":{"thread_ts":stamp}}),"",SendOutcome::Uncertain),
            (200,json!({"ok":false,"error":"not_in_channel"}),"",SendOutcome::Rejected),
            (429,Value::Null,"Retry-After: 7\r\n",SendOutcome::RateLimited(Some(Duration::from_secs(7)))),
            (503,Value::Null,"",SendOutcome::Uncertain),
        ] {
            let (actual,())=tokio::join!(packet.send(),async {
                let message=api_call(&server,"chat.postMessage").await;
                let sent:Value=serde_json::from_slice(&message.body).unwrap();
                assert_eq!(sent,json!({"channel":"C2","text":"&lt;@U123&gt; hello &amp; goodbye","thread_ts":stamp,"parse":"none","mrkdwn":false,"unfurl_links":false,"unfurl_media":false}));
                message.reply(status,&body.to_string(),headers).await.unwrap();
            });
            assert_eq!(actual,expected);
        }
        let (lost,_)=tokio::join!(packet.send(),async {drop(api_call(&server,"chat.postMessage").await);});
        assert_eq!(lost,SendOutcome::Uncertain);
        let mut other=address.clone();
        other.installation.id="T9.U1".into();
        assert!(bot.replies(&other,Uuid::new_v4(),"test").is_err());
        let mut alias=address;
        alias.conversation.room="U4".into();
        assert_eq!(bot.send_audio(&alias,b"x").await,SendOutcome::Rejected);
    }).await.unwrap();
}

#[tokio::test]
async fn private_downloads_check_source_before_auth_and_length_before_release() {
    timeout(LIMIT, async {
        let (server, bot, mut inbox, mut peer) = ready().await;
        let picture = file(
            &mut peer,
            &mut inbox,
            &format!("https://files.slack.com{PATH}"),
        )
        .await;
        assert_eq!(bot.fetch(&picture, 3).await.unwrap_err(), Issue::TooLarge);
        for (status, body, header, expected) in [
            (200, "data", "", Ok(())),
            (
                200,
                "data",
                "Content-Range: bytes 0-3/8\r\n",
                Err(Issue::Invalid),
            ),
            (200, "abc", "", Err(Issue::Invalid)),
            (200, "extra", "", Err(Issue::TooLarge)),
            (
                302,
                "",
                "Location: https://example.invalid\r\n",
                Err(Issue::Invalid),
            ),
        ] {
            let (result, ()) = tokio::join!(bot.fetch(&picture, 4), async {
                let req = Request::read(&server, &format!("GET {PATH}"))
                    .await
                    .unwrap();
                assert!(
                    req.headers
                        .contains(&format!("authorization: bearer {BOT}\r\n"))
                );
                assert!(!req.headers.contains(APP));
                req.reply(status, body, header).await.unwrap();
            });
            if let Ok(bytes) = &result {
                assert_eq!(bytes.as_slice(), b"data");
            }
            assert_eq!(result.map(|_| ()), expected);
        }
        for invalid in [
            "https://files.slack.com@other.invalid/files-pri/T1-F3/file",
            "https://files.slack.com/files-pri/T3-F3/download/file",
            "https://files.slack.com/files-pri/T1-F3/foo/%2e%2e/file",
            "https://files.slack.com/files-pri/T1-F3/a%2fb",
            "https://files.slack.com/files-pri/T1-F3/",
            "https://files.slack.com/files-pri/no-team/file",
            "https://files.slack.com/files-pri/T1-X3/file",
            UPLOAD,
        ] {
            let input = file(&mut peer, &mut inbox, invalid).await;
            assert_eq!(bot.fetch(&input, 4).await.unwrap_err(), Issue::Invalid);
        }
    })
    .await
    .unwrap();
}

async fn ticket(server: &TcpListener, reply: Value) {
    let request = api_call(server, "files.getUploadURLExternal").await;
    assert_eq!(request.body, b"filename=reply.wav&length=5");
    request.json(reply).await.unwrap();
}

#[tokio::test]
async fn upload_ticket_stays_separate_and_publication_requires_a_matching_file() {
    timeout(LIMIT,async{
        let (server,bot,mut inbox,mut peer)=ready().await;
        let address=thread(&mut peer,&mut inbox).await;
        assert_eq!(bot.send_audio(&address,&[]).await,SendOutcome::Rejected);
        for (response,expected) in [
            (json!({"ok":false,"error":"ratelimited"}),SendOutcome::RateLimited(None)),
            (json!({"ok":true,"upload_url":"https://other.invalid/upload/v1/code","file_id":"F5"}),SendOutcome::Rejected),
            (json!({"ok":true,"file_id":"F5"}),SendOutcome::Rejected),
            (json!({"ok":true,"upload_url":UPLOAD,"file_id":"../oops"}),SendOutcome::Rejected),
        ] {
            let (outcome,())=tokio::join!(bot.send_audio(&address,b"audio"),ticket(&server,response));
            assert_eq!(outcome,expected);
        }
        for (status,answer,expected) in [
            (200,json!({"ok":true,"files":[{"id":"F5"}]}),SendOutcome::Sent),
            (200,json!({"ok":true,"files":[{"id":"F8"}]}),SendOutcome::Uncertain),
            (200,json!({"ok":false}),SendOutcome::Rejected),
            (429,Value::Null,SendOutcome::RateLimited(None)),
            (503,Value::Null,SendOutcome::Uncertain),
            (408,json!({"ok":false,"error":"ratelimited"}),SendOutcome::Uncertain),
            (202,Value::Null,SendOutcome::Uncertain),
            (0,Value::Null,SendOutcome::Uncertain),
            (302,Value::Null,SendOutcome::Rejected),
        ] {
            let (outcome,())=tokio::join!(bot.send_audio(&address,b"audio"),async {
                ticket(&server,json!({"ok":true,"file_id":"F5","upload_url":UPLOAD})).await;
                let upload=Request::read(&server,"POST /upload/v1/single-use").await.unwrap();
                assert!(!upload.headers.contains("authorization:") && !upload.headers.contains(BOT) && !upload.headers.contains(APP));
                assert_eq!(upload.body,b"audio");
                if status==302 {
                    upload.reply(302,"","Location: https://example.invalid\r\n").await.unwrap();
                    return;
                }
                upload.reply(200,"OK - 5","").await.unwrap();
                let message=api_call(&server,"files.completeUploadExternal").await;
                let body:Value=serde_json::from_slice(&message.body).unwrap();
                assert_eq!(body,json!({"files":[{"id":"F5","title":"Kuru reply"}],"channel_id":"C2","thread_ts":"10.000500"}));
                if status!=0{message.reply(status,&answer.to_string(),"").await.unwrap();}
            });
            assert_eq!(outcome,expected);
        }
    }).await.unwrap();
}
