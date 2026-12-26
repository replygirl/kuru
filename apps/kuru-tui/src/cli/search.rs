//! One set of query filters for interactive and command-line inspection.
use super::*;
use kuru_memory::{SearchPage, SearchQuery, SearchRequest};

#[derive(Debug, Parser)]
#[command(name = "search", disable_help_subcommand = true)]
pub struct Search {
    /// Literal words. A phrase ranks above separated matches.
    #[arg(value_name="TEXT",num_args=1..,required_unless_present="open")]
    words: Vec<String>,
    /// Exact part or relationship ID.
    #[arg(long, value_name = "ID")]
    owner: Option<String>,
    /// Exact originating session ID.
    #[arg(long, value_name = "ID")]
    session: Option<String>,
    /// Limit to one record kind. Selecting tool includes tool results.
    #[arg(long,value_parser=["message","note","episode","digest","summary","report","profile","tool"])]
    kind: Option<String>,
    /// Include tool results.
    #[arg(long)]
    tools: bool,
    /// Return the best matches, or order instead by the record sequence.
    #[arg(long,value_parser=["relevance","newest","oldest"])]
    order: Option<String>,
    /// Page size from 1 to 50, by default 10.
    #[arg(long)]
    limit: Option<usize>,
    /// Repeat the query and filters with a previous next token.
    #[arg(long)]
    cursor: Option<String>,
    /// Reopen one checked search source without running a new query.
    #[arg(long,value_name="SOURCE",conflicts_with_all=["words","owner","session","kind","tools","order","limit","cursor"])]
    open: Option<String>,
}

impl Search {
    pub(super) fn request(&self) -> Result<SearchRequest> {
        if let Some(source) = &self.open {
            return Ok(SearchRequest::Open {
                source: source.clone(),
            });
        }
        let mut query = SearchQuery::new(self.words.join(" "));
        query.owner = self.owner.clone();
        query.session = self.session.clone();
        query.tools = self.tools;
        query.cursor = self.cursor.clone();
        if let Some(limit) = self.limit {
            ensure!((1..=50).contains(&limit), "use a search limit from 1 to 50");
            query.limit = limit;
        }
        if let Some(kind) = &self.kind {
            query.kind = Some(serde_json::from_value(serde_json::Value::String(
                kind.clone(),
            ))?);
        }
        if let Some(order) = &self.order {
            query.order = serde_json::from_value(serde_json::Value::String(order.clone()))?;
        }
        Ok(SearchRequest::Find { query })
    }

    pub(crate) fn terminal(args: &str) -> Option<SearchQuery> {
        let args =
            Self::try_parse_from(std::iter::once("search").chain(args.split_whitespace())).ok()?;
        match args.request().ok()? {
            SearchRequest::Find { query } => Some(query),
            SearchRequest::Open { .. } => None,
        }
    }
}

/// A read can stop immediately. Its owner cancels on connection loss and
/// the command still joins normal checked store cleanup.
pub(super) async fn run(
    operation: impl Future<Output = Result<SearchPage>>,
    signal: &mut Option<crate::headless::RunSignal>,
) -> Result<()> {
    let interrupt = signal.get_or_insert_with(|| Box::pin(ctrl_c_cancellation()));
    let page = tokio::select! {
        biased;
        result = interrupt => {
            result.context("listen for search cancellation")?;
            bail!("memory search cancelled");
        },
        result = operation => result?,
    };
    memory_json(page).await
}
