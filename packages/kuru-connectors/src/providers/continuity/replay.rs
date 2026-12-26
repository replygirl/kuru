use super::*;

pub(in crate::providers) struct Wire {
    pub(in crate::providers) body: Value,
    pub(in crate::providers) payload: Vec<u8>,
    pub(in crate::providers) context: ContextEstimate,
    pub(in crate::providers) opaque: Vec<Range<usize>>,
    pub(in crate::providers) anchors: Anchors,
}

impl PreparedResponsesRequest {
    fn prefix(&self) -> usize {
        self.body["input"].as_array().map_or(0, Vec::len) - self.input.len()
    }

    pub(in crate::providers) fn plain(&mut self) -> Wire {
        let prefix = self.prefix();
        let mut opaque = self.native_output_ranges.clone().unwrap_or_default();
        for range in &mut opaque {
            range.start += prefix;
            range.end += prefix;
        }
        Wire {
            body: self.body.take(),
            payload: std::mem::take(&mut self.payload),
            context: self.context.clone(),
            opaque,
            anchors: Anchors::new(),
        }
    }
}

struct Group {
    owner: Binding,
    range: Range<usize>,
    output: Vec<Value>,
    before: usize,
    after: usize,
}

impl Continuity {
    pub(in crate::providers) fn select(
        &mut self,
        provider: &ResponsesProvider,
        request: &CompletionRequest,
        plain: &PreparedResponsesRequest,
        pending: Option<&Pending>,
        projection: &vision::Projection,
        environment: Option<&str>,
    ) -> Result<Option<Wire>> {
        let target = provider
            .recipient(environment)
            .context("missing native recipient")?;
        self.route = Some(target);
        // A tool continuation can only retain groups admitted on the preceding
        // hop. Start with that original total, then deduct those still sent.
        let live = plain.native_output_ranges.as_ref().and(pending);
        let anchors = live.map(|prior| &prior.anchors);
        let newly_considered = u64::from(live.is_none());
        self.omitted = live.map_or(0, |prior| prior.omitted + prior.anchors.len() as u64);
        let Some(current) = request.current_message_count else {
            return Ok(None);
        };
        if self.private_len == 0
            || self.rows.is_empty()
            || self.refused
            || plain.context.ensure_fits().is_err()
        {
            return Ok(None);
        }
        let end = request
            .messages
            .len()
            .checked_sub(current)
            .context("invalid current input")?;
        ensure!(self.private_len <= end, "invalid private input boundary");
        // Newest first. Reserve transport capacity before copying values
        // into a final request. Gaps or ineligible groups leave plain input.
        let mut groups = vec![];
        let mut bytes = plain.payload.len();
        let mut limit = plain.input.len();
        for row in self
            .rows
            .iter()
            .rev()
            .filter(|row| row.from_end <= self.private_len)
        {
            let Some(stored) = &row.stored else {
                self.omitted += newly_considered;
                continue;
            };
            let Some(owner) = self.owner(request, target, &stored.turn, &stored.invocation) else {
                continue;
            };
            if anchors.is_some_and(|map| !map.contains_key(&owner)) {
                // Already part of the mandatory live handshake or absent
                // from the input that produced it.
                continue;
            }
            let start = end - row.from_end;
            let Ok(record) = serde_json::from_str::<record::Record>(&stored.material) else {
                self.omitted += newly_considered;
                continue;
            };
            // A different recipient or a deliberately changed assistant row
            // is outside this request, even when there is space to spare.
            if !request.messages[..end]
                .get(start)
                .is_some_and(|message| record.eligible(owner, message))
            {
                continue;
            }
            self.omitted += newly_considered;
            let Some(group) = group(
                record,
                stored,
                owner,
                start,
                &request.messages[..end],
                anchors,
                &plain.input,
            ) else {
                continue;
            };
            let next = bytes
                .saturating_sub(group.before)
                .saturating_add(group.after);
            if group.range.end > limit || next > crate::MAX_BYTES || projection.check(next).is_err()
            {
                continue;
            }
            limit = group.range.start;
            bytes = next;
            groups.push(group);
        }
        if groups.is_empty() {
            return Ok(None);
        }
        // Usually one final measurement. Only an overflow needs a bounded
        // search, and the exact final estimate always controls admission.
        let mut count = groups.len();
        let mut upper = count;
        let mut lower = 0;
        let mut selected = None;
        while count > lower {
            let projected = project(provider.model_route(), plain, &groups[..count], projection)?;
            if projected.context.ensure_fits().is_ok() {
                lower = count;
                selected = Some(projected);
            } else {
                upper = count - 1;
            }
            count = lower + (upper - lower).div_ceil(2);
        }
        self.omitted = self.omitted.saturating_sub(lower as u64);
        Ok(selected)
    }
}

fn group(
    record: record::Record,
    stored: &Previous,
    owner: Binding,
    start: usize,
    messages: &[Message],
    anchors: Option<&Anchors>,
    plain: &[Value],
) -> Option<Group> {
    let (mut output, calls) = record.restore(stored, messages.get(start)?)?;
    let position = anchors
        .and_then(|map| map.get(&owner))
        .map_or(start, |range| range.start);
    let mut consumed = 1;
    if !calls.is_empty() {
        // Settlement order can differ from proposal order. Preserve local
        // annotations, but don't splice in unrelated messages or text that
        // happens to resemble an output. Media slots retain their order.
        let mut results = BTreeMap::new();
        let mut annotations = vec![];
        while results.len() < calls.len() {
            let message = messages.get(start + consumed)?;
            let source = plain.get(position + consumed)?;
            if message.role == "kuru-hook" {
                annotations.push(source.clone());
            } else {
                let [
                    ContentBlock::ToolResult {
                        call_id, output, ..
                    },
                    rest @ ..,
                ] = &message.blocks[..]
                else {
                    return None;
                };
                if message.role != "tool" {
                    return None;
                }
                let text = output_text(output);
                let image = !rest.is_empty();
                let value = if !image {
                    Value::String(text)
                } else {
                    let [ContentBlock::Image { .. }] = rest else {
                        return None;
                    };
                    let mut content = source["content"].as_array()?.clone();
                    content.first_mut()?["text"] = Value::String(text);
                    Value::Array(content)
                };
                if results
                    .insert(call_id, (value, image.then_some(consumed)))
                    .is_some()
                {
                    return None;
                }
            }
            consumed += 1;
        }
        let mut last_image = 0;
        for id in calls {
            let (value, image) = results.remove(&id)?;
            if let Some(index) = image {
                if index <= last_image {
                    return None;
                }
                last_image = index;
            }
            output.push(json!({"type":"function_call_output","call_id":id,"output":value}));
        }
        output.extend(annotations);
    }
    let range = position..position + consumed;
    if anchors.is_some_and(|map| map.get(&owner) != Some(&range)) {
        return None;
    }
    let before = serde_json::to_vec(plain.get(range.clone())?).ok()?.len() - 1;
    let after = serde_json::to_vec(&output).ok()?.len() - 1;
    Some(Group {
        owner,
        range,
        output,
        before,
        after,
    })
}

fn project(
    route: ModelRoute,
    plain: &PreparedResponsesRequest,
    groups: &[Group],
    projection: &vision::Projection,
) -> Result<Wire> {
    let prefix = plain.prefix();
    let mut cursor = 0;
    let mut items = vec![];
    let mut anchors = Anchors::new();
    let mut opaque = vec![];
    let mut removed = 0;
    let mut added = 0;
    for group in groups.iter().rev() {
        items.extend_from_slice(&plain.input[cursor..group.range.start]);
        for item in &group.output {
            if item["type"] == "reasoning" {
                let index = prefix + items.len();
                opaque.push(index..index + 1);
            }
            items.push(item.clone());
        }
        cursor = group.range.end;
        anchors.insert(group.owner, group.range.clone());
        removed += group.before as u64;
        added += group.after as u64;
    }
    // Every retained live range follows the full historical prefix.
    if let Some(ranges) = &plain.native_output_ranges {
        for range in ranges {
            ensure!(range.start >= cursor, "overlapping native history");
            let start = prefix + items.len() + (range.start - cursor);
            opaque.push(start..start + range.len());
        }
    }
    items.extend_from_slice(&plain.input[cursor..]);
    let mut body = plain.body.clone();
    if prefix != 0 {
        items.insert(0, body["input"][0].take());
    }
    body["input"] = Value::Array(items);
    let payload = serde_json::to_vec(&body)?;
    ensure!(
        payload.len() <= crate::MAX_BYTES,
        "historical projection exceeded transport bound"
    );
    projection.check(payload.len())?;
    let (input, sizing) = estimate_native_input(route, &body, &payload, Some(&opaque))?;
    let mut context = plain.context.clone();
    context.estimated_input_tokens = input.saturating_add(projection.images.tokens);
    context.final_body_bytes = (payload.len() + projection.images.bytes) as u64;
    context.sizing = sizing;
    if let Some(source) = context.sources.iter_mut().find(|source| {
        matches!(
            source.kind,
            ContextSourceKind::SelectedInput | ContextSourceKind::NativeContinuation
        )
    }) {
        source.serialized_bytes = source.serialized_bytes.saturating_sub(removed);
        source.estimated_tokens = estimated_tokens_for_bytes(source.serialized_bytes);
        source.units = source
            .units
            .saturating_sub(groups.iter().map(|group| group.range.len() as u64).sum());
    }
    context.sources.push(ContextSourceSize {
        kind: ContextSourceKind::NativeContinuation,
        mandatory: false,
        units: groups.len() as u64,
        serialized_bytes: added,
        estimated_tokens: estimated_tokens_for_bytes(added),
    });
    Ok(Wire {
        body,
        payload,
        context,
        opaque,
        anchors,
    })
}
