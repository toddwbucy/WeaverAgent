//! conforms: state-store-is-a-port
//! conforms: state-distillate-lands-whole
//! conforms: state-serve-restricts-to-the-session
//!
//! `state-indexes-built-at-load` is not cited here. This file is the port, a
//! `trait Store` declaring what an engine must do, and it builds no index:
//! each engine's `build_indexes` does, under its own naming and against its
//! own store's limits. Citing it from the declaration would assert it of
//! every engine that implements the trait, including one written later and
//! watched by nothing. Each engine holds it where its code and its
//! instrument are.
//!
//! The custody, per `weaver-state-Spec` section 3: sqlite behind the seam,
//! never reached as a file, the distillate landing whole or not at all.

/// The custodian's parse of the opener's election, whose meaning is the
/// `election` term in `weaver-coordinator-state-contract`'s Vocabulary.
/// The paths drive index DDL here. Selection belongs to the tee, per
/// `weaver-trace-Spec` section 11, rather than to this representation.
#[derive(Debug, Clone, PartialEq)]
pub struct Election {
    /// Carried from the opener as a seam fact, not consulted by this custodian.
    pub all_kinds: bool,
    /// Parsed kind/path pairs whose paths drive index DDL.
    /// An empty path list requires no indexes here.
    pub keys: Vec<(String, Vec<String>)>,
}

impl Default for Election {
    fn default() -> Self {
        Election {
            all_kinds: true,
            keys: Vec::new(),
        }
    }
}

/// Values parsed from one frame and landed whole by the store, per the
/// `distillate` term in `weaver-coordinator-state-contract`'s Vocabulary.
/// Pair values remain the frame's raw text; this crate does not select them.
/// `carried` holds the pairs the tee carries for the operator's rules apart
/// from the election, and `elided` the paths it left out of them for size
/// (`weaver-trace-Spec` section 11): the rules read them and neither lands
/// (`weaver-state-Spec` section 4). `past_carrying` says the frame's own length
/// passes the bound the tee adds a rule's pairs under, so it added none and
/// named none.
#[derive(Debug, Clone, PartialEq)]
pub struct Distillate {
    pub session: String,
    pub run: String,
    pub turn: Option<String>,
    pub kind: String,
    pub sequence: i64,
    pub pairs: Vec<(String, String)>,
    pub carried: Vec<(String, String)>,
    pub elided: Vec<String>,
    pub past_carrying: bool,
}

impl Distillate {
    /// **Whether the tee may have left a path out for size**: the frame names
    /// it in `elided`, or passes the length under which the tee adds and names
    /// anything and does not hold the path. In such a frame a member the line
    /// never held reads the same, and is judged as left out. The envelope's
    /// members cross in every frame, so none of them is ever left out.
    pub fn left_out(&self, path: &str) -> bool {
        self.elided.iter().any(|named| named == path)
            || (self.past_carrying
                && !path.starts_with("envelope.")
                && !self.pairs.iter().any(|(held, _)| held == path))
    }
}

/// What custody refuses. The set is small because the charter is: a
/// custodian that answered richly would be growing a voice the serve
/// direction has not given it.
#[derive(Debug)]
pub enum CustodyFault {
    /// The store could not open or the schema could not stand.
    StoreUnavailable(String),
    /// A distillate failed to land on a fault of the store itself, the
    /// engine full, its size limit, an I/O fault or damage. The transaction
    /// rolled back whole, and the holdings now lack what the trace holds.
    LandingFailed(String),
    /// **A distillate the schema's constraints refuse**, per
    /// `weaver-state-Spec` section 3: the designed outcome for what the
    /// schema does not admit, the transaction rolled back whole. Never a
    /// fault of the store (the #99 area 1 grade of N2).
    LandingRefused(String),
    /// A save point could not be taken, written, read or adopted. The
    /// holdings stand as they stood, and the ask goes unanswered.
    SavePoint(String),
}

/// **A named query the member proved at open**: its statement, its
/// parameters by name with their `:` prefix, and, per result column, whether
/// the column is a declared table's `json` column read as it is, whose values
/// the `query` ask splices raw (`weaver-state-Spec` section 4), and **the
/// tables taking appends or rules it reads**, from the authorizer's `SQLITE_READ`
/// actions as it prepared, which name the answer's mark (section 4), and
/// whether it reads the store's `part`, which marks the answer `external`.
/// `types` holds each parameter's declared type, in the order of
/// `parameters`. Held for the `query` ask.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvenQuery {
    pub name: String,
    pub sql: String,
    pub parameters: Vec<String>,
    pub types: Vec<weaver_types::ParameterType>,
    pub json_columns: Vec<bool>,
    pub reads_appended: Vec<String>,
    pub reads_part: bool,
    /// The most rows an answer holds, stated by a row of `queries` and by no
    /// query of the schema.
    pub most_rows: Option<u64>,
    /// The sentence that hands the rows to the model, where a row of `queries`
    /// holds one: an answer carries it as its last member.
    pub frame: Option<String>,
}

/// **The queries held as rows, as the store holds them now**
/// (`weaver-state-Spec` section 3): each one in key order, or the first row
/// that does not prove.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowQueries {
    /// The laid schema declares no `queries`.
    Undeclared,
    Proved(Vec<RowIdentity>),
    Refused(RowRefused),
}

/// **A proven row of `queries` by its digests**: its name, the sha256 of its
/// text, and the sha256 of its `frame` where it holds one, as `restored`
/// answers them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowIdentity {
    pub name: String,
    pub sha256: String,
    pub frame_sha256: Option<String>,
}

/// **The row of `queries` that does not prove**: its name, or `row.<n>` for
/// its place in key order from 0 where its name is no identifier, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowRefused {
    pub name: String,
    pub fault: String,
}

/// **A named append the member proved at open**, per `weaver-state-Spec`
/// section 3 (`state-management-spec-15` VB-APPEND): its table, the columns
/// its bindings fill in the file's order, those of them the harness fills, the
/// key's column, whose number the store assigns, and the one `INSERT` the
/// member built from them and prepared under an authorizer that allows
/// inserting into that table alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvenAppend {
    pub name: String,
    pub table: String,
    pub columns: Vec<String>,
    pub fills: Vec<(String, FillInput)>,
    pub numbered: String,
    pub sql: String,
}

/// **A prepared write the member proved at open**, per `weaver-state-Spec`
/// section 3: what it does, its table, the columns its statement binds, those
/// of them the harness fills, the key's column where the table's key is one
/// number the store assigns, and the one statement the member built, prepared under an authorizer that
/// allows that action on that table alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvenWrite {
    pub name: String,
    pub does: weaver_types::WriteAction,
    pub table: String,
    pub columns: Vec<String>,
    pub fills: Vec<(String, FillInput)>,
    pub numbered: Option<String>,
    pub sql: String,
}

/// **What the harness fills in a change of a declared table's row**, each a
/// text: the turn's identity, the UTC time and the origin it computes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FillInput {
    Turn,
    Time,
    Origin,
}

impl FillInput {
    fn spelled(self) -> &'static str {
        match self {
            FillInput::Turn => "turn",
            FillInput::Time => "time",
            FillInput::Origin => "origin",
        }
    }
}

/// **What the `prepare` ask answers** (`weaver-state-Spec` section 4): the
/// change as the member would run it, or why it would not, one of
/// `unknown-write`, `values`, `no-row` and `row-stands`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrepareAnswer {
    Refused(&'static str),
    Prepared(PreparedChange),
}

/// **A change the member would run**: what it does, its table, the columns the
/// harness fills and by what, and the whole row that stands where it changes or
/// removes one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedChange {
    pub does: weaver_types::WriteAction,
    pub table: String,
    pub fills: Vec<(String, FillInput)>,
    pub before: Option<String>,
}

impl PrepareAnswer {
    /// The `prepare` ask's answer value, spelled.
    pub fn answer(&self) -> String {
        use weaver_types::WriteAction;
        use weaver_types::write_grammar::quoted;
        let prepared = match self {
            PrepareAnswer::Refused(reason) => return format!("{{\"refused\":{}}}", quoted(reason)),
            PrepareAnswer::Prepared(prepared) => prepared,
        };
        let does = match prepared.does {
            WriteAction::Add => "add",
            WriteAction::Change => "change",
            WriteAction::Remove => "remove",
        };
        let fills: Vec<String> = prepared
            .fills
            .iter()
            .map(|(column, input)| format!("{}:{}", quoted(column), quoted(input.spelled())))
            .collect();
        let before = prepared
            .before
            .as_deref()
            .map(|row| format!(",\"before\":{row}"))
            .unwrap_or_default();
        format!(
            "{{\"does\":\"{does}\",\"table\":{},\"fills\":{{{}}}{before}}}",
            quoted(&prepared.table),
            fills.join(",")
        )
    }
}

/// **A trace filter rule the member proved at open**, per `weaver-state-Spec`
/// section 3 (`state-management-spec-16` TF-RULE): the kind and the conditions
/// it matches a line by, its table, its copies in the file's order, and the
/// one `INSERT` the member built from them and the three columns it fills,
/// prepared under an authorizer that allows inserting into that table alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvenRule {
    pub name: String,
    pub kind: String,
    pub conditions: Vec<weaver_types::RuleCondition>,
    pub table: String,
    pub copies: Vec<ProvenCopy>,
    pub sql: String,
}

/// **One column a proven rule fills**, with what judges its value: the
/// column's type, whether it is required, and the path of the member it
/// copies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvenCopy {
    pub column: String,
    pub column_type: weaver_types::ColumnType,
    pub required: bool,
    pub path: String,
}

/// **An append's outcome**, held by its record's `run` and `sequence` until
/// the `append` ask reads it (`weaver-state-Spec` section 4): the row landed
/// with its event row, the table refused it, or the laid schema declares no
/// append of the record's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppendOutcome {
    Landed,
    LandingRefused,
    UnknownAppend,
}

impl AppendOutcome {
    /// The `append` ask's answer value, `"landed"` or `{"refused":R}`.
    pub fn answer(self) -> serde_json::Value {
        match self {
            AppendOutcome::Landed => serde_json::json!("landed"),
            AppendOutcome::LandingRefused => serde_json::json!({"refused": "landing-refused"}),
            AppendOutcome::UnknownAppend => serde_json::json!({"refused": "unknown-append"}),
        }
    }
}

/// **The origins in their order of trust**, least trusted first, the order
/// the query answer's mark is read in (`weaver-state-Spec` section 4,
/// `state-management-spec-15` VB-ORIGIN). `filter` is a rule's row's alone,
/// next to `external` since a copied row may hold the world's words.
pub const ORIGINS: [&str; 7] = [
    "external", "filter", "tool", "model", "loop", "runtime", "operator",
];

/// **An origin's place in [`ORIGINS`]**, a text no origin spells read as
/// `external`, the least trusted, so the mark is never more trusted than a
/// row it covers.
pub fn origin_rank(origin: &str) -> usize {
    ORIGINS.iter().position(|each| *each == origin).unwrap_or(0)
}

/// **The `tables` answer's bound**, 262144 bytes of its value's spelling, the
/// bound of the one frame the nine are laid in (`weaver-state-Spec` section
/// 4).
pub const TABLES_ANSWER_BOUND: usize = 262_144;

/// **The `query` answer's bound**, 65280 bytes of its value's spelling
/// (`weaver-state-Spec` section 4, `weaver-coordinator-loop-contract` section
/// 2.2): a row past it is left to `more`, and column names past it refuse
/// `bound`.
pub const QUERY_ANSWER_BOUND: usize = 65_280;

/// **The `query` ask's time bound**, 500 milliseconds from the member's read
/// of the ask's frame, the statement's preparation included
/// (`weaver-state-Spec` section 4): a run past it is interrupted and answers
/// `interrupted`.
pub const QUERY_TIME_BOUND: std::time::Duration = std::time::Duration::from_millis(500);

/// **The longest string or blob a `query` ask's run may make**, 1 MiB
/// (`SQLITE_LIMIT_LENGTH` for the run alone, `weaver-state-Spec` section 4):
/// one function call is one step of the engine, so the time bound cannot
/// interrupt it, and a call growing a value past this fails at once and
/// answers `engine`. A value a query returns is far inside it, the answer's
/// bound being 65,280 bytes.
pub const QUERY_LENGTH_BOUND: i32 = 1 << 20;

/// **A `query` ask's answer value**: a refusal by its name, or the value
/// `{"columns":[...],"rows":[...],"more":B}` spelled as a written value is
/// (`weaver-state-Spec` section 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueryAnswer {
    /// `unknown-query`, `parameters`, `value-type`, `interrupted` or `bound`.
    Refused(&'static str),
    /// The value's spelling, at most [`QUERY_ANSWER_BOUND`] bytes.
    Answered(String),
}

/// **Why the laid schema did not stand**: a table the engine refused, or a
/// named query, a named append or a rule that did not prove, by its name. The member says
/// the fault on its standard error and answers the `restored` ask with the
/// refusal, so the load refuses before `load` is authored. A store that
/// failed while the schema stood, no fault of the schema's, is `Store`: the
/// member exits as it does for every store fault at open, and answers no
/// `restored` that would blame the schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SchemaRefusal {
    Table { name: String, fault: String },
    Query { name: String, fault: String },
    Append { name: String, fault: String },
    Write { name: String, fault: String },
    Rule { name: String, fault: String },
    Store { fault: String },
}

impl SchemaRefusal {
    /// The reason the `restored` ask answers: `query-refused: <name>` for a
    /// query, per `weaver-coordinator-state-contract` section 2, `append-refused:
    /// <name>` for an append, `write-refused: <name>` for a prepared write,
    /// `rule-refused: <name>` for a rule, and
    /// `schema-refused: <name>` for a table the engine would not stand.
    /// A store's failure is no refusal and the member answers none for it, so
    /// its reason names the store and never the schema.
    pub fn reason(&self) -> String {
        match self {
            SchemaRefusal::Table { name, .. } => format!("schema-refused: {name}"),
            SchemaRefusal::Query { name, .. } => format!("query-refused: {name}"),
            SchemaRefusal::Append { name, .. } => format!("append-refused: {name}"),
            SchemaRefusal::Write { name, .. } => format!("write-refused: {name}"),
            SchemaRefusal::Rule { name, .. } => format!("rule-refused: {name}"),
            SchemaRefusal::Store { .. } => "store-failed".into(),
        }
    }
}

/// **The store is a port**, per `weaver-state-Spec` section 3 and the ruling of
/// 2026-09-04: every engine implements the whole of it, the ingest and the
/// serve speak to this and never to an engine, and this is the one place a
/// query language is spelled, each engine in its own dialect.
pub trait Store {
    /// Stand the agent's laid schema at open, before any distillate and any
    /// adoption: every named query, named append and rule proved, then every
    /// declared table stood, whole or not at all.
    fn stand_schema(&mut self, schema: &weaver_types::SchemaFile) -> Result<(), SchemaRefusal>;
    /// Build the elected keys' indexes, read from the seam's opener.
    fn index_election(&mut self, election: &Election) -> Result<(), CustodyFault>;
    /// Land one distillate whole or not at all, and run the laid rules on it
    /// inside the same landing (`weaver-state-Spec` section 4). Answers what
    /// each rule the line matched did, in the file's order, a refused row
    /// among them; an `Err` landed nothing and answers no outcome.
    fn land(
        &mut self,
        distillate: &Distillate,
    ) -> Result<Vec<crate::filter::RuleLanding>, CustodyFault>;
    /// **Whether a distillate is a part of a declared table's install**, per
    /// `weaver-state-Spec` sections 3 and 4: a turnless `state.write` whose key
    /// names a declared table or one of its numbered parts. Such a part the
    /// table refuses refuses the whole install, so the member holds that
    /// refusal as it holds a failed landing, and no save point is taken over
    /// the parts that landed before it.
    fn is_table_part(&self, distillate: &Distillate) -> bool;
    /// **Whether a distillate is a change of a declared table's row that the
    /// laid schema holds**: `None` for any kind but `state.append`,
    /// `state.change` and `state.remove`, `Some(false)` where it names no
    /// append or write of the laid schema that does what its kind says. The
    /// member sorts the outcome from this and the landing
    /// (`weaver-state-Spec` section 4).
    fn append_named(&self, distillate: &Distillate) -> Option<bool>;
    /// **What an append or a write of the laid schema would do with
    /// `values`**, judged before any record of it stands and changing nothing
    /// (`weaver-state-Spec` section 4, the `prepare` ask).
    fn prepare(
        &self,
        name: &str,
        values: &[(String, weaver_types::write_grammar::Strict)],
    ) -> Result<PrepareAnswer, CustodyFault>;
    /// **The nine tables' rows**, the `tables` ask's value spelled
    /// (`weaver-state-Spec` section 4): one member for each of the nine the
    /// laid schema declares, each row an object of its columns in the table's
    /// order, a null column left out, the rows in key order. `None` where the
    /// spelling passes [`TABLES_ANSWER_BOUND`].
    fn tables(&self) -> Result<Option<String>, CustodyFault>;
    /// **The queries held as rows**, proved again after every restore and
    /// every landing that changed them (`weaver-state-Spec` section 3).
    fn row_queries(&self) -> RowQueries;
    /// **A proven query's mark**, the least trusted origin any row of the
    /// tables taking appends or rules that it reads has held since the member opened,
    /// `external` for a query that reads the store's `part`, or `None` where
    /// it reads neither or none of those tables has held a row
    /// (`weaver-state-Spec` section 4). Held for the `query` ask.
    fn mark(&self, query: &str) -> Option<&'static str>;
    /// **Run a named query**, per `weaver-state-Spec` section 4: the
    /// statement the proof stood, prepared again on the live store under the
    /// same authorizer, its parameters judged against the declared ones and
    /// bound by name, its run interrupted once `deadline` has passed, and its
    /// answer bounded at [`QUERY_ANSWER_BOUND`]. `Err` is a store that failed,
    /// which answers nothing.
    fn query(
        &self,
        name: &str,
        params: &[(String, weaver_types::write_grammar::Strict)],
        deadline: std::time::Instant,
    ) -> Result<QueryAnswer, CustodyFault>;
    /// Retire the session's prior holdings and stand the election's indexes,
    /// in one transaction, per the preload door's contract.
    fn retire_and_index(&mut self, session: &str, election: &Election) -> Result<(), CustodyFault>;
    /// Every event of the session with its pairs, in landing order.
    fn replay(&self, session: &str) -> Result<Vec<RecalledEvent>, CustodyFault>;
    /// How many events the store holds, every session counted.
    fn held(&self) -> Result<i64, CustodyFault>;
    /// The session's shape: its runs in order, each with its kinds counted.
    fn shape(&self, session: &str) -> Result<Vec<RunShape>, CustodyFault>;
    /// The session's message events, bounded to the last `last_turns` turns
    /// where a bound is given.
    fn recall(
        &self,
        session: &str,
        last_turns: Option<u64>,
    ) -> Result<Vec<RecalledEvent>, CustodyFault>;
    /// The session's seated prefix as custody holds it, per the contract's
    /// `identity` ask of 2026-09-04: the turnless `message.system` events
    /// in landing order with their pairs, empty where the session holds
    /// none.
    fn identity(&self, session: &str) -> Result<Vec<RecalledEvent>, CustodyFault>;
    /// **The newest write the session holds under `key`**, per the contract's
    /// `read` ask of 2026-12-03 and `weaver-state-Spec` section 4: the
    /// `value` pair, as it crossed, of the `state.write` row of greatest `id`
    /// in the session whose `key` pair is the key's canonical JSON and which
    /// carries a `value` pair, or `None` where the session holds none, with
    /// the row's `run`, `sequence` and `id`, which name the write the answer
    /// chose (`weaver-coordinator-state-contract` section 2, `written`). **A
    /// declared table's rows are read by a named query and not here**: a
    /// turnless write of a table's name, or of a part of it, that a save point
    /// brought is no write this answers, whatever the table's `access`.
    fn read(&self, session: &str, key: &str) -> Result<Option<HeldWrite>, CustodyFault>;
    /// The whole database serialized, the save point's image, per
    /// `weaver-state-Spec` section 3.
    fn image(&self) -> Result<Vec<u8>, CustodyFault>;
    /// Judge an image without adopting it: what its own catalog says its
    /// schema is, what position its holdings cover, and the prefix they
    /// carry for the session, all read from a scratch copy, so a stamp is
    /// never trusted over the bytes it claims to stamp and an answer can be
    /// built before anything moves. An image that is no database, is in
    /// another encoding than UTF-8, fails the engine's `integrity_check`, or
    /// holds no event table is refused here. That check finds a row missing
    /// from an index. It does not find an entry too many in a partial index,
    /// which the adoption's rebuild of those indexes drops.
    fn judge_image(&self, image: &[u8], session: &str) -> Result<ImageFacts, CustodyFault>;
    /// Replace the holdings whole with an image's, the load's restore,
    /// **as a commit step**, per the
    /// operator's ruling of 2026-10-05 on #1: the election is built on a
    /// scratch copy of the image and the finished image is swapped in whole,
    /// so on any failure the live holdings never move. The image is one
    /// `judge_image` has passed, which the caller runs first; the commit
    /// does not judge it again.
    fn adopt(&mut self, image: &[u8], election: &Election) -> Result<(), CustodyFault>;
    /// **The standing schema as this crate stood it before the store's `turn`
    /// table**: [`Store::schema`] with that table left out, the catalog a save
    /// point taken before the table stamped (`weaver-state-Spec` section 4).
    /// A load judges such a save point against its stamp as taken, and the
    /// adoption stands the table empty.
    fn schema_before_turn(&self) -> Result<String, CustodyFault>;
    /// The schema the holdings stand under, as text: every table, declared
    /// table, standing index, elected index, trigger and view, on the
    /// operator's ruling of 2026-12-11 that the tee's filter is part of the
    /// schema. The save point stamps its digest and a load compares it.
    fn schema(&self) -> Result<String, CustodyFault>;
    /// The trace position the holdings cover: the run and sequence of the
    /// last distillate landed and the last turn that run's holdings carry.
    /// `None` where nothing has landed.
    fn position(&self) -> Result<Option<crate::save_point::Stamp>, CustodyFault>;
}

/// What an image says of itself, read from a scratch copy before any
/// adoption: its schema text as [`Store::schema`] renders it, the position
/// its holdings cover as [`Store::position`] reads it, and the session's
/// seated prefix as [`Store::identity`] serves it.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageFacts {
    pub schema: String,
    pub position: Option<crate::save_point::Stamp>,
    pub identity: Vec<RecalledEvent>,
}

/// One run's shape, the answer's material: the run reference and the held
/// event counts by kind.
#[derive(Debug, Clone, PartialEq)]
pub struct RunShape {
    pub run: String,
    pub kinds: Vec<(String, i64)>,
}

/// An ask as the seam's closed vocabulary spells it, per the contract's
/// section 2, and a frame carrying any other ask name is
/// malformed and answers nothing. **The live `restore` ask is retired** (the
/// operator's ruling of 2026-10-08 on #99): a restore is a reload of state,
/// made only at a load through the descriptor admin hands, so its frame is
/// now one more unknown name.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    /// The session's shape: runs in first-seen order, counts by kind.
    Shape,
    /// The conversation as custody holds it, bounded to the most recent
    /// turns where a bound is given.
    Recall { last_turns: Option<u64> },
    /// Every held event of the declared session, whole, in landing order.
    /// Carries no members: what a replay reads is the session, and the
    /// message kinds `recall` serves are less than it needs.
    Replay,
    /// The boundary as the store states it, read at the enter and the
    /// leave, per the contract as of 2026-09-04. Carries no members.
    Grants,
    /// The session's seated prefix, asked once at every enter before the
    /// decode open, per the contract as of 2026-09-04. Carries no members.
    Identity,
    /// Write a save point and answer its stamp, per the contract's sixth
    /// ask of 2026-10-02. Carries `ask`, the harness's ordinal for this
    /// exchange, per residency from 1 (Codex on #94, round 10), which the
    /// answer and the `finished` answer echo, so a late answer is told from
    /// the retry's by its number. Carries `files` too, always: the sha256 of
    /// the list of the agent's files that the save point is to name
    /// (`weaver-shell-con-Spec` section 11), or `null`.
    Snapshot { ordinal: u64, files: Option<String> },
    /// What the load restored, per the contract's `restored` ask of 2026-10-02.
    /// Carries no members.
    Restored,
    /// **The harness's acknowledgement of a `snapshot` answer**, the one
    /// message on the seam that is not an ask, per the contract as of A3.2
    /// (the operator's ruling of 2026-10-06 on #1): names the ordinal and
    /// the digest it was answered, and the member gives the part its
    /// finished name where both match and answers `finished`.
    Acknowledge { ordinal: u64, digest: String },
    /// **The newest value a loop wrote under a key**, per the contract's
    /// eighth ask of 2026-12-03 (`weaver-coordinator-loop-contract` version 3):
    /// carries `key`, the loop's key, a string of 1 to 255 bytes.
    Read { key: String },
    /// **An append's outcome**, per the contract's `append` ask of
    /// 2026-12-16: `{"ask":"append","run":R,"sequence":S}`, the record's run
    /// and sequence.
    Append { run: String, sequence: u64 },
    /// **The nine tables' rows**, per the contract's `tables` ask of
    /// 2026-12-16: `{"ask":"tables"}`, carrying nothing else.
    Tables,
    /// **What the operator's rules landed and refused**, per the contract's
    /// `filtered` ask of 2026-12-17:
    /// `{"ask":"filtered","run":R,"ordinal":K,"acknowledged":A}`, the
    /// harness's ordinal for the ask, which the answer echoes, and the highest
    /// outcome number it has recorded, 0 for none.
    Filtered {
        run: String,
        ordinal: u64,
        acknowledged: u64,
    },
    /// **How far behind the drive is**, per the contract's `behind` ask:
    /// `{"ask":"behind","ordinal":K}`, the coordinator loop's number of the ask,
    /// which the answer echoes.
    Behind { ordinal: u64 },
    /// **A named query's run**, per the contract's ninth ask of 2026-12-12:
    /// `{"ask":"query","name":N,"params":{...}}`, the name a string and
    /// `params` an object, its members kept in order as the strict reading
    /// holds them, judged against the declared parameters when it runs.
    Query {
        name: String,
        params: Vec<(String, weaver_types::write_grammar::Strict)>,
    },
    /// **What a change of a row would do**, per the contract's `prepare` ask
    /// of 2026-12-29: `{"ask":"prepare","name":N,"values":{...}}`, the name an
    /// append's or a write's of the laid schema, read strictly as `query` is.
    Prepare {
        name: String,
        values: Vec<(String, weaver_types::write_grammar::Strict)>,
    },
}

impl Ask {
    /// Whether the ask carries its number in its own body, and its answer
    /// too. Every other ask carries it as the frame's last member.
    pub fn says_its_number(&self) -> bool {
        matches!(
            self,
            Ask::Snapshot { .. }
                | Ask::Acknowledge { .. }
                | Ask::Filtered { .. }
                | Ask::Behind { .. }
        )
    }

    /// The name the ask's answer carries.
    pub fn answered_as(&self) -> &'static str {
        match self {
            Ask::Shape => "shape",
            Ask::Recall { .. } => "recall",
            Ask::Replay => "replay",
            Ask::Grants => "grants",
            Ask::Identity => "identity",
            Ask::Snapshot { .. } => "snapshot",
            Ask::Restored => "restored",
            Ask::Acknowledge { .. } => "finished",
            Ask::Read { .. } => "read",
            Ask::Append { .. } => "append",
            Ask::Tables => "tables",
            Ask::Filtered { .. } => "filtered",
            Ask::Behind { .. } => "behind",
            Ask::Query { .. } => "query",
            Ask::Prepare { .. } => "prepare",
        }
    }
}

/// Parse a seam frame as an ask, or nothing where it is not one. **An ask
/// frame is one recognized name and no other, and its body is exactly what
/// the contract gives that ask**: an empty object for the five asks that
/// carry no members, exactly `ask` as a count for `snapshot`, at most
/// `last-turns` as a count for `recall`, and exactly `key` as a string of 1
/// to 255 bytes for `read`. A frame naming two asks, or a
/// body carrying anything else, is malformed and answers nothing, per the
/// contract's silence rule, which matters most for `snapshot`, the one ask
/// with a filesystem side effect: presence of its name is not an ask.
pub fn parse_ask(frame: &str) -> Option<Ask> {
    let raw = frame;
    let value: serde_json::Value = serde_json::from_str(frame).ok()?;
    if let Some(acknowledge) = value.get("acknowledge") {
        // `{"acknowledge":{"snapshot":{"ask":N,"digest":"..."}}}` and nothing else.
        let acknowledge = acknowledge.as_object()?;
        if acknowledge.len() != 1 || value.as_object()?.len() != 1 {
            return None;
        }
        let body = acknowledge.get("snapshot")?.as_object()?;
        if body.len() != 2 {
            return None;
        }
        let ordinal = body.get("ask")?.as_u64()?;
        let digest = body.get("digest")?.as_str()?.to_string();
        return Some(Ask::Acknowledge { ordinal, digest });
    }
    // **The asks of 2026-12-16 name themselves as a string**, beside their
    // members: `{"ask":"tables"}` and `{"ask":"append","run":R,"sequence":S}`,
    // and so does `filtered`, of 2026-12-17.
    if let Some(name) = value.get("ask")?.as_str() {
        let frame = value.as_object()?;
        return match name {
            "tables" if frame.len() == 1 => Some(Ask::Tables),
            "append" if frame.len() == 3 => Some(Ask::Append {
                run: frame.get("run")?.as_str()?.to_string(),
                sequence: frame.get("sequence")?.as_u64()?,
            }),
            "filtered" if frame.len() == 4 => Some(Ask::Filtered {
                run: frame.get("run")?.as_str()?.to_string(),
                ordinal: frame.get("ordinal")?.as_u64()?,
                acknowledged: frame.get("acknowledged")?.as_u64()?,
            }),
            "behind" if frame.len() == 2 => Some(Ask::Behind {
                ordinal: frame.get("ordinal")?.as_u64()?,
            }),
            // A backstop: `parse_named` reads the frame strictly, so a member
            // named twice is no frame and only `ask`, `name` and the object
            // admit, which makes three; no frame reaches this guard failing.
            "query" if frame.len() == 3 => {
                parse_named(raw, "params").map(|(name, params)| Ask::Query { name, params })
            }
            "prepare" if frame.len() == 3 => {
                parse_named(raw, "values").map(|(name, values)| Ask::Prepare { name, values })
            }
            _ => None,
        };
    }
    let ask = value.get("ask")?.as_object()?;
    if ask.len() != 1 {
        return None;
    }
    let (name, body) = ask.iter().next()?;
    let body = body.as_object()?;
    let empty = || body.is_empty().then_some(());
    match name.as_str() {
        "shape" => empty().map(|()| Ask::Shape),
        "replay" => empty().map(|()| Ask::Replay),
        "grants" => empty().map(|()| Ask::Grants),
        "identity" => empty().map(|()| Ask::Identity),
        "snapshot" => {
            if body.len() != 2 {
                return None;
            }
            let ordinal = body.get("ask")?.as_u64()?;
            let files = match body.get("files")? {
                serde_json::Value::Null => None,
                serde_json::Value::String(files) if crate::save_point::is_digest(files) => {
                    Some(files.clone())
                }
                _ => return None,
            };
            Some(Ask::Snapshot { ordinal, files })
        }
        "restored" => empty().map(|()| Ask::Restored),
        "recall" => {
            if body.len() > 1 {
                return None;
            }
            let last_turns = match body.get("last-turns") {
                None if body.is_empty() => None,
                None => return None,
                Some(bound) => Some(bound.as_u64()?),
            };
            Some(Ask::Recall { last_turns })
        }
        "read" => {
            if body.len() != 1 {
                return None;
            }
            let key = body.get("key")?.as_str()?;
            (1..=READ_KEY_BOUND)
                .contains(&key.len())
                .then(|| Ask::Read {
                    key: key.to_string(),
                })
        }
        _ => None,
    }
}

/// An object's members as the strict reading holds them, in order.
type Members = Vec<(String, weaver_types::write_grammar::Strict)>;

/// **The `query` or the `prepare` ask's frame read strictly**, so its object
/// keeps its members as written and a member named twice is no ask, as the
/// harness never sends one: `name` a string and `object` an object, and nothing
/// else.
fn parse_named(frame: &str, object: &str) -> Option<(String, Members)> {
    use weaver_types::write_grammar::{Strict, parse_strict};
    let Strict::Object(members) = parse_strict(frame.as_bytes()).ok()? else {
        return None;
    };
    let mut name = None;
    let mut held = None;
    for (member, value) in members {
        match (member.as_str(), value) {
            ("ask", _) => {}
            ("name", Strict::Str(text)) => name = Some(text),
            (member, Strict::Object(value)) if member == object => held = Some(value),
            _ => return None,
        }
    }
    Some((name?, held?))
}

/// The bound on a `read` ask's key, 255 bytes, per the contract's eighth ask:
/// the key a loop writes under is a string of 1 to 255 bytes, so a longer one
/// names no write and the frame is no ask.
const READ_KEY_BOUND: usize = 255;

/// Whether a seam frame is the shape ask, kept for the standing tests: the
/// dispatch reads [`parse_ask`].
pub fn is_shape_ask(frame: &str) -> bool {
    matches!(parse_ask(frame), Some(Ask::Shape))
}

/// **The write a `read` chose**, per the contract's eighth ask and the
/// operator's ruling of 2026-12-09 that "State records the order it admits
/// writes in": the `value` pair as it crossed, and the row's `run` and
/// `sequence`, which name its `state.write` in the record, and its landing
/// ordinal, the event row's `id` (`weaver-state-Spec` section 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldWrite {
    pub value: String,
    pub run: String,
    pub sequence: u64,
    pub landed: u64,
}

/// One recalled event, the recall answer's material: the envelope's facts
/// and the elected pairs as custody kept them.
#[derive(Debug, Clone, PartialEq)]
pub struct RecalledEvent {
    pub session: String,
    pub run: String,
    pub turn: Option<String>,
    pub kind: String,
    pub sequence: i64,
    pub pairs: Vec<(String, String)>,
}

/// Render the recall answer as the contract's frame: each event in the
/// distillate's own shape, envelope and pairs, because custody serves what
/// it kept in the form it kept it.
pub fn render_recall_answer(events: &[RecalledEvent]) -> String {
    format!(
        r#"{{"answer":{{"recall":{{"events":{}}}}}}}"#,
        rendered_events(events)
    ) + "\n"
}

/// **The recall answer within `bound` octets**, per
/// `weaver-coordinator-state-contract` section 3: the events whole where they
/// fit, else the newest whole turns that do and, under `omitted`, how many
/// turns and events were left out. The walk stops at the first turn that does
/// not fit, so nothing is missing between two that came. An event of no turn
/// counts as a turn of its own. Where the newest turn alone does not fit the
/// list is empty, and `omitted` tells that from a session that holds nothing.
pub fn render_recall_within(events: &[RecalledEvent], bound: usize) -> String {
    let whole = render_recall_answer(events);
    if whole.len() <= bound {
        return whole;
    }
    let turns: Vec<&[RecalledEvent]> = events
        .chunk_by(|a, b| a.turn.is_some() && (&a.run, &a.turn) == (&b.run, &b.turn))
        .collect();
    let cut = |rendered: &str, turns: usize, events: usize| {
        format!(
            r#"{{"answer":{{"recall":{{"events":{rendered},"omitted":{{"turns":{turns},"events":{events}}}}}}}}}"#
        ) + "\n"
    };
    // The list's octets without its brackets, a comma ahead of each turn but
    // the first. The counts are those that stand once the turn is kept.
    let (mut list, mut kept_turns, mut kept) = (0, 0, 0);
    for turn in turns.iter().rev() {
        list += rendered_events(turn).len() - 2 + usize::from(kept > 0);
        let (left, out) = (
            turns.len() - kept_turns - 1,
            events.len() - kept - turn.len(),
        );
        if cut("[]", left, out).len() + list > bound {
            break;
        }
        kept_turns += 1;
        kept += turn.len();
    }
    cut(
        &rendered_events(&events[events.len() - kept..]),
        turns.len() - kept_turns,
        events.len() - kept,
    )
}

/// One event's rendering, envelope and pairs, shared by the recall and the
/// replay answers because both serve an event as the distillate's own
/// shape and a second rendering would be a second spelling of one form.
fn rendered_events(events: &[RecalledEvent]) -> String {
    use serde_json::value::{RawValue, to_raw_value};
    use std::collections::BTreeMap;

    let rendered: Vec<_> = events
        .iter()
        .map(|event| {
            let mut envelope = serde_json::Map::new();
            envelope.insert("session".into(), event.session.clone().into());
            envelope.insert("run".into(), event.run.clone().into());
            if let Some(turn) = &event.turn {
                envelope.insert("turn".into(), turn.clone().into());
            }
            envelope.insert("kind".into(), event.kind.clone().into());
            envelope.insert("sequence".into(), event.sequence.to_string().into());
            let pairs: BTreeMap<String, Box<RawValue>> = event
                .pairs
                .iter()
                .map(|(key, value)| {
                    // Splice the stored JSON without interpreting its object order,
                    // number spelling, escapes, or interior whitespace.
                    let parsed = RawValue::from_string(value.clone())
                        .unwrap_or_else(|_| to_raw_value(value).expect("string serializes"));
                    (key.clone(), parsed)
                })
                .collect();
            BTreeMap::from([
                (
                    "envelope",
                    to_raw_value(&envelope).expect("envelope serializes"),
                ),
                ("pairs", to_raw_value(&pairs).expect("raw pairs serialize")),
            ])
        })
        .collect();
    serde_json::to_string(&rendered).expect("raw events serialize")
}

/// Render the replay answer as the contract's frame: every event whole, in
/// landing order, each as the distillate's own shape. The answer names the
/// ask it answers, which is what pairs it without a correlation member, per
/// `weaver-coordinator-state-contract` section 2.
pub fn render_replay_answer(events: &[RecalledEvent]) -> String {
    format!(
        r#"{{"answer":{{"replay":{{"events":{}}}}}}}"#,
        rendered_events(events)
    ) + "\n"
}

/// The answer to `ask` that does not fit, per
/// `weaver-coordinator-state-contract` section 3: the frame's size and the
/// bound, both in octets, in place of what was asked for.
pub fn render_past_bound(ask: &str, bytes: usize, bound: usize) -> String {
    format!(r#"{{"answer":{{"{ask}":{{"past-bound":{{"bytes":{bytes},"bound":{bound}}}}}}}}}"#)
        + "\n"
}

/// A save point's stamp as the `snapshot` answer spells it,
/// per the contract: the name the room holds it under, the position it
/// covers, and the digest of its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavePointAnswer {
    pub name: String,
    pub stamp: crate::save_point::Stamp,
    pub digest: String,
    /// The stamp's `files`, as written.
    pub files: Option<String>,
}

fn stamp_members(answer: &SavePointAnswer) -> serde_json::Map<String, serde_json::Value> {
    let mut members = serde_json::Map::new();
    members.insert("save-point".into(), answer.name.clone().into());
    members.insert("run".into(), answer.stamp.run.clone().into());
    members.insert("sequence".into(), answer.stamp.sequence.into());
    members.insert("turn".into(), answer.stamp.turn.into());
    members.insert("digest".into(), answer.digest.clone().into());
    members.insert("files".into(), answer.files.clone().into());
    members
}

/// The snapshot answer, per the contract:
/// `{"answer":{"snapshot":{"save-point":..,"run":..,"sequence":..,"turn":..,"digest":..,"files":..}}}`.
/// The `finished` answer to the harness's acknowledgement, per the contract as
/// of A3.2: `{"answer":{"finished":{"save-point":"<name>"}}}`.
pub fn render_finished_answer(name: &str, ordinal: u64) -> String {
    let mut frame =
        serde_json::json!({"answer": {"finished": {"ask": ordinal, "save-point": name}}})
            .to_string();
    frame.push('\n');
    frame
}

/// The snapshot answer echoes the ask's ordinal beside the stamp's six
/// members (Codex on #94, round 10).
pub fn render_snapshot_answer(answer: &SavePointAnswer, ordinal: u64) -> String {
    let mut members = stamp_members(answer);
    members.insert("ask".into(), ordinal.into());
    let mut frame =
        serde_json::json!({"answer": {"snapshot": serde_json::Value::Object(members)}}).to_string();
    frame.push('\n');
    frame
}

/// What the load restored, held from the opener on and answered to the
/// `restored` ask, per the contract's `restored` ask of 2026-10-02.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Restored {
    /// The stamp of the save point the member restored, its digest with it.
    Lineage {
        digest: String,
        stamp: crate::save_point::Stamp,
        /// The save point's `files`.
        files: Option<String>,
    },
    /// No save point was handed to the member and it stood empty.
    Empty,
    /// A save point was handed and refused, for the reason named.
    Refused(String),
}

/// The restored answer: `{"answer":{"restored":{"lineage":{...}}}}`,
/// `{"answer":{"restored":{}}}`, or
/// `{"answer":{"restored":{"refused":"schema-mismatch"}}}`.
/// **`queries` stands beside what was restored where the schema declares the
/// table and nothing was refused**: a list of each row's [`RowIdentity`], or
/// `{"refused":"<name>"}` for the first row that does not prove. The
/// answer of a schema without the table is as it was.
pub fn render_restored_answer(
    restored: &Restored,
    queries: &RowQueries,
    landed: Option<&crate::changes::Landed>,
) -> String {
    let mut body = match restored {
        Restored::Lineage {
            digest,
            stamp,
            files,
        } => serde_json::json!({"lineage": {
            "digest": digest,
            "run": stamp.run,
            "sequence": stamp.sequence,
            "turn": stamp.turn,
            "files": files,
        }}),
        Restored::Empty => serde_json::json!({}),
        Restored::Refused(reason) => serde_json::json!({"refused": reason}),
    };
    if !matches!(restored, Restored::Refused(_)) {
        // What the load landed over it from the changes file, per
        // `weaver-state-Spec` section 3.1.
        if let Some(landed) = landed {
            body["changes"] = serde_json::json!({
                "run": landed.run,
                "count": landed.changes,
                "sequence": landed.sequence,
            });
        }
        match queries {
            RowQueries::Undeclared => {}
            RowQueries::Proved(held) => {
                body["queries"] = held
                    .iter()
                    .map(|row| {
                        let mut named = serde_json::json!({"name": row.name, "sha256": row.sha256});
                        if let Some(digest) = &row.frame_sha256 {
                            named["frame_sha256"] = digest.as_str().into();
                        }
                        named
                    })
                    .collect();
            }
            RowQueries::Refused(row) => {
                body["queries"] = serde_json::json!({"refused": row.name});
            }
        }
    }
    let mut frame = serde_json::json!({"answer": {"restored": body}}).to_string();
    frame.push('\n');
    frame
}

/// The grants answer: the surface's lines in the engine's order, per the
/// contract's answer shape `{"answer":{"grants":{"surface":[...]}}}`.
pub fn render_grants_answer(surface: &[String]) -> String {
    let mut frame = serde_json::json!({"answer": {"grants": {"surface": surface}}}).to_string();
    frame.push('\n');
    frame
}

/// The identity answer: the seated prefix's events, each the distillate's
/// own shape, per the contract's `{"answer":{"identity":{"messages":[...]}}}`.
/// An empty list is an answer, the first load of the session.
pub fn render_identity_answer(events: &[RecalledEvent]) -> String {
    format!(
        r#"{{"answer":{{"identity":{{"messages":{}}}}}}}"#,
        rendered_events(events)
    ) + "\n"
}

/// The read answer, per the contract's eighth ask:
/// `{"answer":{"read":{"found":true,"value":V,"written":{"run":R,"sequence":N,"landed":L}}}}`,
/// `V` the held `value` pair spliced exactly as it crossed and never
/// re-rendered, so the loop reads back the bytes it wrote, and `written` the
/// write the answer chose, or `{"answer":{"read":{"found":false}}}` where the
/// session holds no write under the key. The answer carries no envelope, so at
/// the value's bound of 61440 bytes the frame is 61,567 with its newline and
/// the run reference's spelling inside its quotes, 61,823 at most at a run
/// id's bound (the contract's section 2).
pub fn render_read_answer(write: Option<&HeldWrite>) -> String {
    match write {
        Some(write) => {
            let run = serde_json::to_string(&write.run).expect("a string renders");
            format!(
                r#"{{"answer":{{"read":{{"found":true,"value":{},"written":{{"run":{run},"sequence":{},"landed":{}}}}}}}}}"#,
                write.value, write.sequence, write.landed
            ) + "\n"
        }
        None => "{\"answer\":{\"read\":{\"found\":false}}}\n".to_string(),
    }
}

/// Render the shape answer as the contract's frame, one answer frame on
/// the channel, the runs in the order the query gave them.
pub fn render_shape_answer(runs: &[RunShape]) -> String {
    let entries: Vec<serde_json::Value> = runs
        .iter()
        .map(|shape| {
            let kinds: serde_json::Map<String, serde_json::Value> = shape
                .kinds
                .iter()
                .map(|(kind, count)| (kind.clone(), serde_json::Value::from(*count)))
                .collect();
            serde_json::json!({"run": shape.run, "kinds": kinds})
        })
        .collect();
    let mut frame = serde_json::json!({"answer": {"shape": {"runs": entries}}}).to_string();
    frame.push('\n');
    frame
}

/// Read a distillate from the frame the contract carries, or refuse it.
pub fn parse_distillate(frame: &str) -> Option<Distillate> {
    use serde_json::value::RawValue;
    let top: std::collections::BTreeMap<&str, &RawValue> = serde_json::from_str(frame).ok()?;
    let envelope: serde_json::Value = serde_json::from_str(top.get("envelope")?.get()).ok()?;
    // The pair values land as the raw text that crossed, never re-rendered,
    // because the distillate is a projection of the canonical form and a
    // reshaping here would break that on the last step.
    // What the tee carries for the rules is read the same way.
    let raw_pairs = |member: &str| -> Option<Vec<(String, String)>> {
        let Some(raw) = top.get(member) else {
            return Some(Vec::new());
        };
        let pairs: std::collections::BTreeMap<String, &RawValue> =
            serde_json::from_str(raw.get()).ok()?;
        Some(
            pairs
                .into_iter()
                .map(|(key, value)| (key, value.get().to_string()))
                .collect(),
        )
    };
    let pairs = raw_pairs("pairs")?;
    let carried = raw_pairs("carried")?;
    let elided = match top.get("elided") {
        Some(raw) => serde_json::from_str(raw.get()).ok()?,
        None => Vec::new(),
    };
    // Measured as the tee measures it, the frame with its one newline, whether
    // or not the reader took that off.
    let length = frame.strip_suffix('\n').unwrap_or(frame).len() + 1;
    let past_carrying = length > weaver_types::write_grammar::CARRYING_ELECTED_BOUND
        && !top.contains_key("carried")
        && !top.contains_key("elided");
    Some(Distillate {
        session: envelope.get("session")?.as_str()?.to_string(),
        run: envelope.get("run")?.as_str()?.to_string(),
        turn: envelope
            .get("turn")
            .and_then(|t| t.as_str())
            .map(str::to_string),
        kind: envelope.get("kind")?.as_str()?.to_string(),
        // The canonical form spells the sequence as a string and the
        // distillate carries that spelling, so the conversion to the row's
        // integer happens here, at the landing, and a spelling that does
        // not convert refuses the frame whole.
        sequence: envelope
            .get("sequence")?
            .as_str()?
            .parse()
            .ok()
            .filter(|sequence: &i64| *sequence >= 0)?,
        pairs,
        carried,
        elided,
        past_carrying,
    })
}

/// A branch's record as the tee distils it, for the engine's restore tests
/// (#697): its identity, the conversation it inherited as `message.restored`
/// rows, then its own turn. The election names the turned message kinds and
/// not the restored one, so the restored rows reach custody by the tee's
/// whole-distill rule alone.
// Test-only hook kept here (#118): the sqlite suite reaches it as `crate::store`.
#[cfg(all(test, feature = "sqlite"))]
pub(crate) fn branch_record() -> Vec<Distillate> {
    let election = weaver_trace::Election {
        all_kinds: false,
        keys: ["message.user", "message.assistant"]
            .iter()
            .map(|kind| weaver_trace::ElectedKind {
                kind: (*kind).into(),
                paths: vec!["role".into(), "content".into()],
            })
            .collect(),
        carried: Vec::new(),
    };
    let line = |sequence: u32, turn: Option<&str>, kind: &str, role: &str, text: &str| {
        let turn = turn
            .map(|t| format!(r#","turn":"{t}""#))
            .unwrap_or_default();
        format!(
            concat!(
                r#"{{"session":"s-branch","run":"r-branch"{turn},"kind":"{kind}","#,
                r#""sequence":"{sequence}","subsystem":"coordinator","wall_ms":1,"#,
                r#""monotonic_ns":"{sequence}","payload":{{"role":"{role}","#,
                r#""content":[{{"type":"text","text":"{text}"}}]}}}}"#
            ),
            turn = turn,
            kind = kind,
            sequence = sequence,
            role = role,
            text = text
        )
    };
    [
        line(1, None, "message.system", "system", "You are Karl."),
        line(2, None, "message.restored", "user", "inherited question"),
        line(3, None, "message.restored", "assistant", "inherited answer"),
        line(4, Some("t-1"), "message.user", "user", "hello"),
        line(5, Some("t-1"), "message.assistant", "assistant", "hi"),
    ]
    .iter()
    .map(|line| {
        let frame = weaver_trace::distill(line, &election).expect("the tee distils the line");
        parse_distillate(&frame).expect("custody parses the frame")
    })
    .collect()
}

/// What a restore from that branch is answered with: the identity, the
/// inherited exchange with its role and content, then the branch's own
/// turn, in landing order. A bounded recall, the seat's after a flush,
/// answers the newest turns alone and none of the turnless rows.
// Test-only hook kept here (#118): the sqlite suite reaches it as `crate::store`.
#[cfg(all(test, feature = "sqlite"))]
pub(crate) fn assert_branch_recall(whole: &[RecalledEvent], bounded: &[RecalledEvent]) {
    let kinds: Vec<&str> = whole.iter().map(|e| e.kind.as_str()).collect();
    assert_eq!(
        kinds,
        [
            "message.system",
            "message.restored",
            "message.restored",
            "message.user",
            "message.assistant"
        ],
        "the inherited exchange is recalled between the identity and the branch's turn"
    );
    let pair = |event: &RecalledEvent, key: &str| {
        event
            .pairs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    assert_eq!(pair(&whole[1], "role"), r#""user""#);
    assert_eq!(
        pair(&whole[1], "content"),
        r#"[{"type":"text","text":"inherited question"}]"#
    );
    assert_eq!(pair(&whole[2], "role"), r#""assistant""#);
    let bounded: Vec<&str> = bounded.iter().map(|e| e.kind.as_str()).collect();
    assert_eq!(
        bounded,
        ["message.user", "message.assistant"],
        "a bounded recall answers the newest turn and no turnless row"
    );
}

#[cfg(test)]
mod tests;
