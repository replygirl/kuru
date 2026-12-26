use super::*;
use crate::images::PreparedImage;
use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use std::io::Cursor;

pub(in crate::providers) async fn picture(side: u32) -> ContentBlock {
    let pixels = RgbImage::from_fn(side, side, |x, y| {
        let pixel = (x + y * side).wrapping_mul(0x7f4a7c15).to_le_bytes();
        Rgb([pixel[1], pixel[2], pixel[3]])
    });
    let mut png = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(pixels)
        .write_to(&mut png, ImageFormat::Png)
        .unwrap();
    PreparedImage::from_bytes(png.into_inner())
        .await
        .unwrap()
        .block()
}

pub(in crate::providers) fn uri(picture: &ContentBlock) -> String {
    let ContentBlock::Image {
        media_type,
        data_base64,
    } = picture
    else {
        panic!("expected image")
    };
    format!("data:{media_type};base64,{}", data_base64.as_str())
}

fn input_with(picture: ContentBlock) -> CompletionRequest {
    let mut req = request();
    req.messages[0].blocks.push(picture);
    req.messages[0].blocks.push(ContentBlock::Text {
        text: "finish".into(),
    });
    req
}

#[tokio::test]
async fn mixed_user_and_tool_images_keep_order_across_native_calls_and_stay_with_one_actor() {
    let call = |id: &str| {
        stream(vec![
            done(
                0,
                json!({"type":"reasoning","encrypted_content":"opaque","summary":[],
            "role":"user","content":[{"type":"input_image","image_url":""}]}),
            ),
            done(
                1,
                json!({"type":"function_call","name":"image_read","arguments":"{}","call_id":id}),
            ),
            completed(),
        ])
    };
    let peer = Peer::new(vec![
        Reply::json(json!({"models":[
            {"slug":"no-pictures","max_input_images":0},
            {"slug":"text","input_modalities":["text"]},
            {"slug":"empty-payload","max_payload_bytes":0}
        ]})),
        call("first"),
        message("isolated"),
        call("second"),
        message("finished"),
    ])
    .await;
    let (provider, _manager, _directory) = subscription(&peer).await;
    provider.models().await.unwrap();
    for model in ["no-pictures", "text", "empty-payload"] {
        assert!(!provider.supports_image_tools(model));
    }
    assert!(provider.supports_image_tools("gpt-5.6-sol"));
    let first = picture(256).await;
    let second = picture(9).await;
    let mut req = input_with(first.clone());
    req.model = "gpt-5.6-sol".into();
    req.shared_instruction_prefix_bytes = Some(6);
    req.context_budget = Some(
        ContextBudget::resolve(
            kuru_core::Sourced::configured_assumption(8192),
            None,
            Some(256),
        )
        .unwrap(),
    );
    let initial = provider.estimate_context(&req).await.unwrap();
    assert!(estimated_tokens_for_bytes(initial.final_body_bytes) > 8192);
    initial.ensure_fits().unwrap();
    let visual = initial
        .sources
        .iter()
        .find(|s| s.kind == ContextSourceKind::ImageInput)
        .unwrap();
    assert_eq!((visual.units, visual.estimated_tokens), (1, 64));
    assert_eq!(visual.serialized_bytes, uri(&first).len() as u64);
    assert!(!serde_json::to_string(&initial).unwrap().contains("base64"));
    provider.complete(req.clone()).await.unwrap();
    let mut isolated = request();
    isolated.actor = "project/other".into();
    provider.complete(isolated).await.unwrap();
    let mut receipt = Message::tool_result("first", json!({"width":9}), false);
    receipt.blocks.push(second.clone());
    req.messages.push(receipt);
    // A failed preflight after changing model must neither send nor
    // consume the previous call chain. Re-evaluate the real model on retry.
    for (model, reason) in [
        ("text", "does not support image input"),
        ("no-pictures", "image count limit"),
    ] {
        let mut changed = req.clone();
        changed.model = model.into();
        assert!(
            provider
                .estimate_context(&changed)
                .await
                .unwrap_err()
                .to_string()
                .contains(reason)
        );
        assert!(
            provider
                .complete(changed)
                .await
                .unwrap_err()
                .to_string()
                .contains(reason)
        );
    }
    let continued = provider.estimate_context(&req).await.unwrap();
    assert!(continued.native_continuation_mandatory);
    assert!(
        continued
            .sources
            .iter()
            .any(|s| s.kind == ContextSourceKind::ImageInput
                && s.units == 2
                && s.estimated_tokens == 65)
    );
    let mut short = req.clone();
    short.context_budget = Some(
        ContextBudget::resolve(kuru_core::Sourced::configured_assumption(64), None, Some(8))
            .unwrap(),
    );
    assert!(
        provider
            .complete(short)
            .await
            .unwrap_err()
            .is::<kuru_core::ContextTooLarge>()
    );
    provider.complete(req.clone()).await.unwrap();
    req.messages.push(Message::tool_result(
        "second",
        json!(["ordinary array"]),
        false,
    ));
    provider.complete(req).await.unwrap();
    let log = peer.requests.lock().await;
    let log = &log[1..];
    assert_eq!(log.len(), 4);
    assert_eq!(
        initial.final_body_bytes,
        serde_json::to_vec(&log[0].body).unwrap().len() as u64
    );
    assert_eq!(
        continued.final_body_bytes,
        serde_json::to_vec(&log[2].body).unwrap().len() as u64
    );
    assert!(!log[1].body.to_string().contains("image_url"));
    let content = &log[0].body["input"][1]["content"];
    assert_eq!(content[0], json!({"type":"input_text","text":"hello"}));
    assert_eq!(
        content[1],
        json!({"type":"input_image","image_url":uri(&first),"detail":"high"})
    );
    assert_eq!(content[2], json!({"type":"input_text","text":"finish"}));
    for entry in &log[2..] {
        let items = &entry.body["input"];
        assert_eq!(&items[1]["content"], content);
        assert_eq!(items[2]["content"][0]["image_url"], "");
        let out = &items[4];
        assert_eq!(out["type"], "function_call_output");
        assert_eq!(out["call_id"], "first");
        assert_eq!(
            out["output"][0],
            json!({"type":"input_text","text":"{\"width\":9}"})
        );
        assert_eq!(out["output"][1]["type"], "input_image");
        assert_eq!(out["output"][1]["image_url"], uri(&second));
    }
    assert_eq!(log[3].body["input"][7]["output"], "[\"ordinary array\"]");
}

#[tokio::test]
async fn compaction_prefix_respects_visual_limits_without_splitting_a_source() {
    let peer = Peer::new(vec![Reply::json(json!({"models":[
        {"slug":"one","max_input_images":1},
        {"slug":"text","input_modalities":["text"]}
    ]}))])
    .await;
    let (provider, _manager, _directory) = subscription(&peer).await;
    provider.models().await.unwrap();
    let mut base = request();
    base.model = "one".into();
    let mut photo = Message::text("user", "see");
    photo.blocks.push(picture(4).await);
    let source = [photo.clone(), Message::text("assistant", "answer"), photo];
    let fit = largest_fitting_context_prefix(&provider, &base, &source)
        .await
        .unwrap();
    assert_eq!(fit.selected_messages, 2);
    assert!(
        fit.estimate
            .sources
            .iter()
            .any(|s| s.kind == ContextSourceKind::ImageInput && s.units == 1)
    );
    base.model = "text".into();
    let error = largest_fitting_context_prefix(&provider, &base, &source)
        .await
        .unwrap_err();
    assert!(error.to_string().contains("does not support image input"));
}

#[tokio::test]
async fn incompatible_models_and_count_payload_and_context_refusals_are_independent() {
    let peer = Peer::new(vec![
        Reply::json(json!({"models":[
            {"slug":"text","input_modalities":["text"],"capabilities":{"future":true}},
            {"slug":"disabled","capabilities":{"image_input":false}},
            {"slug":"one","input_modalities":["text","image"],"max_input_images":1},
            {"slug":"small","max_payload_bytes":256},
            {"slug":"unmapped","capabilities":{"new_flag":true}},
        ]})),
        message("accepted"),
    ])
    .await;
    let (provider, _manager, _directory) = subscription(&peer).await;
    let models = provider.models().await.unwrap();
    assert!(models[0].metadata.capabilities["future"].value);
    assert!(!models[0].metadata.capabilities["image_input"].value);
    assert!(models[2].metadata.capabilities["image_input"].value);
    assert!(!models[4].metadata.capabilities.contains_key("image_input"));
    let image = picture(2).await;
    for (model, count, why) in [
        ("text", 1, "does not support image input"),
        ("disabled", 1, "does not support image input"),
        ("one", 2, "image count limit"),
        ("small", 1, "image payload limit"),
        ("unmapped", 1501, "image count limit"),
    ] {
        let mut req = request();
        req.model = model.into();
        req.messages[0]
            .blocks
            .extend(std::iter::repeat_n(image.clone(), count));
        for err in [
            provider.estimate_context(&req).await.unwrap_err(),
            provider.complete(req).await.unwrap_err(),
        ] {
            assert!(err.to_string().contains(why), "{err:?}");
            assert!(!format!("{err:?}").contains("iVBOR"));
        }
    }
    let mut req = input_with(image);
    req.model = "unmapped".into();
    let estimate = provider.estimate_context(&req).await.unwrap();
    req.context_budget = Some(
        ContextBudget::resolve(
            kuru_core::Sourced::configured_assumption(estimate.estimated_input_tokens),
            None,
            Some(1),
        )
        .unwrap(),
    );
    assert!(
        provider
            .complete(req.clone())
            .await
            .unwrap_err()
            .is::<kuru_core::ContextTooLarge>()
    );
    assert_eq!(peer.requests.lock().await.len(), 1);
    req.context_budget = None;
    provider.complete(req).await.unwrap();
    assert_eq!(peer.requests.lock().await.len(), 2);
}

#[tokio::test]
async fn malformed_or_misplaced_images_are_denied_even_with_a_valid_leading_signature() {
    let peer = Peer::new(vec![]).await;
    let (provider, _manager, _directory) = subscription(&peer).await;
    let image = picture(8).await;
    let mut broken = image.clone();
    if let ContentBlock::Image { data_base64, .. } = &mut broken {
        *data_base64 = data_base64.as_str()[..32].into();
    }
    let error = provider.complete(input_with(broken)).await.unwrap_err();
    assert!(error.to_string().contains("could not be decoded"));
    let mut req = input_with(image.clone());
    for role in ["assistant", "system", "tool", "developer"] {
        req.messages[0].role = role.into();
        assert!(provider.complete(req.clone()).await.is_err());
    }
    req.messages[0] = Message::tool_result("denied", json!("not allowed"), true);
    req.messages[0].blocks.push(image);
    assert!(provider.complete(req.clone()).await.is_err());
    assert!(DemoProvider.complete(req).await.is_err());
    assert!(peer.requests.lock().await.is_empty());
}

#[tokio::test]
async fn a_full_request_has_no_room_for_a_tool_image_and_still_continues() {
    let peer = Peer::new(vec![
        stream(vec![
            done(
                0,
                json!({"type":"function_call","name":"image_read","arguments":"{}","call_id":"first"}),
            ),
            completed(),
        ]),
        message("finished"),
    ])
    .await;
    let (provider, _manager, _directory) = subscription(&peer).await;
    // Eight pictures at the largest prepared size are exactly the decoded
    // limit, so a ninth of any size is too much.
    let large = PreparedImage::from_bytes(crate::images::fixture_png(2048, 2048))
        .await
        .unwrap();
    let mut req = request();
    req.messages[0]
        .blocks
        .extend(std::iter::repeat_n(large.block(), 8));
    let mut read = crate::images::Attachments::default();
    read.push(
        PreparedImage::from_bytes(crate::images::fixture_png(1, 1))
            .await
            .unwrap(),
    )
    .unwrap();
    // Nothing is known about a request that was never sent.
    provider.check_tool_images(&req.actor, &read).await.unwrap();
    provider.complete(req.clone()).await.unwrap();
    let refusal = provider
        .check_tool_images(&req.actor, &read)
        .await
        .unwrap_err();
    assert!(refusal.is::<crate::images::RequestLimit>(), "{refusal:#}");
    provider
        .check_tool_images("project/other", &read)
        .await
        .unwrap();
    req.messages
        .push(Message::tool_result("first", json!("no room"), true));
    provider.complete(req).await.unwrap();
}
