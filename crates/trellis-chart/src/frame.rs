//! Columnar data: a [`Frame`] of named columns of one length, each either numbers
//! ([`Column::Numeric`], `NaN` for a missing value) or categories ([`Categorical`], its levels
//! in the order they first appear unless an order is given).
//!
//! # Live data
//!
//! A frame grows a row at a time ([`Frame::push_row`], [`Frame::extend_rows`]): one value a
//! column, in the columns' order, each of its column's kind. Given a most rows
//! ([`Frame::set_max_rows`]) it keeps only the newest that many, dropping the oldest as new rows
//! come: a rolling window.
//!
//! A categorical column keeps its levels when rows drop, even a level whose last row has gone:
//! a series' colour is its level's place among the levels, so keeping them keeps every other
//! series' colour (and the gone one's, should it come back) where it was. The cost is that a
//! column fed ever new names keeps every name it has seen; past eight levels a chart folds the
//! eighth onwards into "Other". To forget levels, build the column again.
//!
//! Columns stay contiguous (`&[f64]`, what every statistic reads): dropping the oldest rows
//! moves the rest down, one `memmove` of the column per call, so a push into a full frame of
//! `n` rows is O(n) and [`Frame::extend_rows`] of `k` rows is O(n + k), not O(n·k). A ring
//! buffer would make each push O(1) but every read a copy or two slices; and a chart that
//! shows the frame reads all of its rows whenever they change anyway (O(n)), so the move does
//! not change what a live chart costs a frame.

use std::fmt;

/// What can go wrong building or reading a [`Frame`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameError {
    /// A column's length differs from the frame's.
    LengthMismatch {
        /// The column added.
        column: String,
        /// The frame's length.
        expected: usize,
        /// The column's length.
        found: usize,
    },
    /// A column of this name is already in the frame.
    DuplicateColumn(String),
    /// No column has this name.
    MissingColumn(String),
    /// The column is not of the kind asked for.
    WrongKind {
        /// The column.
        column: String,
        /// The kind asked for.
        expected: ColumnKind,
    },
    /// A level given twice in an order.
    DuplicateLevel(String),
    /// A row has not one value a column.
    RowLength {
        /// The frame's number of columns.
        expected: usize,
        /// The row's number of values.
        found: usize,
    },
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FrameError::LengthMismatch { column, expected, found } => {
                write!(f, "column {column:?} has {found} values, the frame {expected}")
            }
            FrameError::DuplicateColumn(name) => write!(f, "column {name:?} is already in the frame"),
            FrameError::MissingColumn(name) => write!(f, "no column {name:?}"),
            FrameError::WrongKind { column, expected } => write!(f, "column {column:?} is not {expected:?}"),
            FrameError::DuplicateLevel(level) => write!(f, "level {level:?} is given twice"),
            FrameError::RowLength { expected, found } => {
                write!(f, "a row has {found} values, the frame {expected} columns")
            }
        }
    }
}

impl std::error::Error for FrameError {}

/// The kind of a [`Column`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ColumnKind {
    /// Numbers.
    Numeric,
    /// Categories.
    Categorical,
}

/// A column of categories: each row a level's index, or missing.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Categorical {
    levels: Vec<String>,
    codes: Vec<Option<usize>>,
    /// Whether its levels were given ([`Categorical::with_order`]): a value pushed that is not
    /// one of them is missing, not a new level.
    closed: bool,
}

impl Categorical {
    /// Categories from their values, the levels in the order they first appear.
    pub fn new<S: AsRef<str>>(values: impl IntoIterator<Item = S>) -> Categorical {
        Categorical::from_options(values.into_iter().map(Some))
    }

    /// Categories from values that may be missing (`None`), the levels in the order they first
    /// appear.
    pub fn from_options<S: AsRef<str>>(values: impl IntoIterator<Item = Option<S>>) -> Categorical {
        let mut levels: Vec<String> = Vec::new();
        let codes = values
            .into_iter()
            .map(|value| {
                let value = value?;
                let value = value.as_ref();
                Some(match levels.iter().position(|level| level == value) {
                    Some(code) => code,
                    None => {
                        levels.push(value.to_owned());
                        levels.len() - 1
                    }
                })
            })
            .collect();
        Categorical { levels, codes, closed: false }
    }

    /// Categories in a given order of levels; a value not in `order` counts as missing (as a
    /// chart given an order shows only those levels).
    pub fn with_order<S: AsRef<str>, L: AsRef<str>>(
        values: impl IntoIterator<Item = S>,
        order: impl IntoIterator<Item = L>,
    ) -> Result<Categorical, FrameError> {
        let mut levels: Vec<String> = Vec::new();
        for level in order {
            let level = level.as_ref();
            if levels.iter().any(|known| known == level) {
                return Err(FrameError::DuplicateLevel(level.to_owned()));
            }
            levels.push(level.to_owned());
        }
        let codes = values.into_iter().map(|value| levels.iter().position(|level| level == value.as_ref())).collect();
        Ok(Categorical { levels, codes, closed: true })
    }

    /// The levels, in order.
    pub fn levels(&self) -> &[String] {
        &self.levels
    }

    /// Each row's level index, `None` where missing.
    pub fn codes(&self) -> &[Option<usize>] {
        &self.codes
    }

    /// Row `row`'s level, `None` where missing or past the end.
    pub fn get(&self, row: usize) -> Option<&str> {
        let code = (*self.codes.get(row)?)?;
        self.levels.get(code).map(String::as_str)
    }

    /// The number of rows.
    pub fn len(&self) -> usize {
        self.codes.len()
    }

    /// Whether there are no rows.
    pub fn is_empty(&self) -> bool {
        self.codes.is_empty()
    }

    /// Add a row: `value`'s level (a new one, last, if not seen yet and the levels were not
    /// given), or missing.
    fn push(&mut self, value: Option<&str>) {
        let code = value.and_then(|value| match self.levels.iter().position(|level| level == value) {
            Some(code) => Some(code),
            None if self.closed => None,
            None => {
                self.levels.push(value.to_owned());
                Some(self.levels.len() - 1)
            }
        });
        self.codes.push(code);
    }

    /// `values` split by level, in level order: each level's values that are present (a
    /// missing category or a `NaN` value drops the row). Rows past the shorter of the two are
    /// ignored; a [`Frame`] keeps its columns one length.
    pub fn split(&self, values: &[f64]) -> Vec<Vec<f64>> {
        let mut groups = vec![Vec::new(); self.levels.len()];
        for (code, value) in self.codes.iter().zip(values) {
            if let (Some(code), false) = (code, value.is_nan())
                && let Some(group) = groups.get_mut(*code)
            {
                group.push(*value);
            }
        }
        groups
    }
}

/// A column of a [`Frame`].
#[derive(Clone, Debug, PartialEq)]
pub enum Column {
    /// Numbers, `NaN` for a missing value.
    Numeric(Vec<f64>),
    /// Categories.
    Categorical(Categorical),
}

impl Column {
    /// A numeric column.
    pub fn numeric(values: impl Into<Vec<f64>>) -> Column {
        Column::Numeric(values.into())
    }

    /// A categorical column, levels in first-seen order.
    pub fn categorical<S: AsRef<str>>(values: impl IntoIterator<Item = S>) -> Column {
        Column::Categorical(Categorical::new(values))
    }

    /// The number of rows.
    pub fn len(&self) -> usize {
        match self {
            Column::Numeric(values) => values.len(),
            Column::Categorical(categories) => categories.len(),
        }
    }

    /// Whether there are no rows.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Drop the first `count` rows (all of them if fewer), the levels kept.
    fn drop_front(&mut self, count: usize) {
        match self {
            Column::Numeric(values) => drop(values.drain(..count.min(values.len()))),
            Column::Categorical(categories) => drop(categories.codes.drain(..count.min(categories.codes.len()))),
        }
    }

    /// Whether `value` is of this column's kind.
    fn takes(&self, value: &Value<'_>) -> bool {
        matches!((self, value), (Column::Numeric(_), Value::Number(_)) | (Column::Categorical(_), Value::Category(_)))
    }

    /// Add `value` as a row (of this column's kind, checked by [`Column::takes`]).
    fn push_value(&mut self, value: &Value<'_>) {
        match (self, value) {
            (Column::Numeric(values), Value::Number(number)) => values.push(*number),
            (Column::Categorical(categories), Value::Category(level)) => categories.push(*level),
            _ => {}
        }
    }

    /// Its kind.
    pub fn kind(&self) -> ColumnKind {
        match self {
            Column::Numeric(_) => ColumnKind::Numeric,
            Column::Categorical(_) => ColumnKind::Categorical,
        }
    }
}

/// One value of a row pushed into a [`Frame`]: a number for a numeric column, a level (or
/// missing) for a categorical one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value<'a> {
    /// A number; `NaN` for missing.
    Number(f64),
    /// A level; `None` for missing.
    Category(Option<&'a str>),
}

impl From<f64> for Value<'_> {
    fn from(number: f64) -> Self {
        Value::Number(number)
    }
}

impl<'a> From<&'a str> for Value<'a> {
    fn from(level: &'a str) -> Self {
        Value::Category(Some(level))
    }
}

impl<'a> From<Option<&'a str>> for Value<'a> {
    fn from(level: Option<&'a str>) -> Self {
        Value::Category(level)
    }
}

/// Named columns of one length, in the order added; optionally at most so many rows, the
/// newest (see the [module's notes](self) on live data).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Frame {
    columns: Vec<(String, Column)>,
    max_rows: Option<usize>,
}

impl Frame {
    /// A frame of `columns`, in order; an error when a name repeats or a length differs. (No
    /// `Frame::new`, which reads as egui's frame, refused by the look's conventions. An empty
    /// frame is the `Default`.)
    pub fn from_columns<N: Into<String>>(columns: impl IntoIterator<Item = (N, Column)>) -> Result<Frame, FrameError> {
        let mut frame = Self::default();
        for (name, column) in columns {
            frame.push_column(name, column)?;
        }
        Ok(frame)
    }

    /// The frame with a column added; an error when the name is taken or the length differs
    /// from the columns already there.
    pub fn with_column(mut self, name: impl Into<String>, column: Column) -> Result<Frame, FrameError> {
        self.push_column(name, column)?;
        Ok(self)
    }

    /// The frame with a numeric column added (see [`Frame::with_column`]).
    pub fn with_numeric(self, name: impl Into<String>, values: impl Into<Vec<f64>>) -> Result<Frame, FrameError> {
        self.with_column(name, Column::Numeric(values.into()))
    }

    /// The frame with a categorical column added, levels in first-seen order (see
    /// [`Frame::with_column`]).
    pub fn with_categorical<S: AsRef<str>>(
        self,
        name: impl Into<String>,
        values: impl IntoIterator<Item = S>,
    ) -> Result<Frame, FrameError> {
        self.with_column(name, Column::Categorical(Categorical::new(values)))
    }

    /// Add a column; an error, leaving the frame as it was, when the name is taken or the
    /// length differs from the columns already there.
    pub fn push_column(&mut self, name: impl Into<String>, column: Column) -> Result<(), FrameError> {
        let name = name.into();
        if self.columns.iter().any(|(known, _)| *known == name) {
            return Err(FrameError::DuplicateColumn(name));
        }
        if let Some((_, first)) = self.columns.first()
            && first.len() != column.len()
        {
            return Err(FrameError::LengthMismatch { column: name, expected: first.len(), found: column.len() });
        }
        self.columns.push((name, column));
        self.trim();
        Ok(())
    }

    /// Keep at most `max_rows` rows, the newest: rows past it now are dropped, oldest first,
    /// and so are the oldest whenever pushed rows go past it. `None`: no limit (the default).
    pub fn set_max_rows(&mut self, max_rows: Option<usize>) {
        self.max_rows = max_rows;
        self.trim();
    }

    /// The frame keeping at most `max_rows` rows, the newest (see [`Frame::set_max_rows`]).
    pub fn with_max_rows(mut self, max_rows: usize) -> Frame {
        self.set_max_rows(Some(max_rows));
        self
    }

    /// The most rows it keeps, if limited.
    pub fn max_rows(&self) -> Option<usize> {
        self.max_rows
    }

    /// Add a row: one value a column, in the columns' order, each of its column's kind. An
    /// error, leaving the frame as it was, when the row's length or a value's kind is wrong.
    /// Past [`Frame::max_rows`] the oldest row is dropped.
    pub fn push_row(&mut self, row: &[Value<'_>]) -> Result<(), FrameError> {
        self.check_row(row)?;
        self.append(row);
        self.trim();
        Ok(())
    }

    /// Add rows, in order (see [`Frame::push_row`]), dropping the oldest past
    /// [`Frame::max_rows`] once for them all. At a bad row, an error: the rows before it are
    /// added, it and those after it are not.
    pub fn extend_rows<'v, R: AsRef<[Value<'v>]>>(
        &mut self,
        rows: impl IntoIterator<Item = R>,
    ) -> Result<(), FrameError> {
        let mut outcome = Ok(());
        for row in rows {
            if let Err(error) = self.check_row(row.as_ref()) {
                outcome = Err(error);
                break;
            }
            self.append(row.as_ref());
        }
        self.trim();
        outcome
    }

    /// Whether `row` fits the columns: one value each, of its kind.
    fn check_row(&self, row: &[Value<'_>]) -> Result<(), FrameError> {
        if row.len() != self.columns.len() {
            return Err(FrameError::RowLength { expected: self.columns.len(), found: row.len() });
        }
        match self.columns.iter().zip(row).find(|((_, column), value)| !column.takes(value)) {
            Some(((name, column), _)) => Err(FrameError::WrongKind { column: name.clone(), expected: column.kind() }),
            None => Ok(()),
        }
    }

    /// Add `row` (checked by [`Frame::check_row`]).
    fn append(&mut self, row: &[Value<'_>]) {
        for ((_, column), value) in self.columns.iter_mut().zip(row) {
            column.push_value(value);
        }
    }

    /// Drop the oldest rows past [`Frame::max_rows`].
    fn trim(&mut self) {
        let surplus = self.max_rows.map_or(0, |max| self.len().saturating_sub(max));
        if surplus > 0 {
            self.columns.iter_mut().for_each(|(_, column)| column.drop_front(surplus));
        }
    }

    /// The number of rows (zero without columns).
    pub fn len(&self) -> usize {
        self.columns.first().map_or(0, |(_, column)| column.len())
    }

    /// Whether there are no rows.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The columns' names, in the order added.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.columns.iter().map(|(name, _)| name.as_str())
    }

    /// The column named `name`.
    pub fn column(&self, name: &str) -> Result<&Column, FrameError> {
        self.columns
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, column)| column)
            .ok_or_else(|| FrameError::MissingColumn(name.to_owned()))
    }

    /// The numbers of the column named `name`.
    pub fn numeric(&self, name: &str) -> Result<&[f64], FrameError> {
        match self.column(name)? {
            Column::Numeric(values) => Ok(values),
            Column::Categorical(_) => {
                Err(FrameError::WrongKind { column: name.to_owned(), expected: ColumnKind::Numeric })
            }
        }
    }

    /// The categories of the column named `name`.
    pub fn categorical(&self, name: &str) -> Result<&Categorical, FrameError> {
        match self.column(name)? {
            Column::Categorical(categories) => Ok(categories),
            Column::Numeric(_) => {
                Err(FrameError::WrongKind { column: name.to_owned(), expected: ColumnKind::Categorical })
            }
        }
    }

    /// The numbers of column `value` split by the levels of column `by`, in level order (see
    /// [`Categorical::split`]).
    pub fn split(&self, value: &str, by: &str) -> Result<Vec<(&str, Vec<f64>)>, FrameError> {
        let values = self.numeric(value)?;
        let categories = self.categorical(by)?;
        Ok(categories.levels().iter().map(String::as_str).zip(categories.split(values)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_keep_first_seen_order_or_the_order_given() {
        let c = Categorical::new(["b", "a", "b", "c"]);
        assert_eq!(c.levels(), ["b", "a", "c"]);
        assert_eq!(c.codes(), [Some(0), Some(1), Some(0), Some(2)]);
        assert_eq!(c.get(3), Some("c"));
        assert_eq!(c.get(9), None);
        let ordered = Categorical::with_order(["b", "a", "z", "c"], ["c", "b", "a"])
            .expect("an order of known and unknown levels");
        assert_eq!(ordered.levels(), ["c", "b", "a"]);
        assert_eq!(ordered.codes(), [Some(1), Some(2), None, Some(0)], "a value outside the order is missing");
        assert_eq!(Categorical::with_order(["a"], ["a", "a"]), Err(FrameError::DuplicateLevel("a".into())));
        let missing = Categorical::from_options([Some("x"), None, Some("y")]);
        assert_eq!(missing.codes(), [Some(0), None, Some(1)]);
    }

    #[test]
    fn columns_are_found_by_name_and_kind() {
        let frame = Frame::from_columns([
            ("x", Column::numeric([1.0, f64::NAN, 3.0, 4.0])),
            ("g", Column::categorical(["a", "b", "a", "b"])),
        ])
        .expect("columns of one length");
        let chained = Frame::default().with_numeric("x", [1.0, 2.0]).and_then(|f| f.with_categorical("g", ["a", "b"]));
        assert_eq!(chained.map(|f| f.names().count()), Ok(2));
        assert_eq!(frame.len(), 4);
        assert_eq!(frame.names().collect::<Vec<_>>(), ["x", "g"]);
        assert_eq!(frame.numeric("x").map(|x| x.len()), Ok(4));
        assert_eq!(
            frame.numeric("g"),
            Err(FrameError::WrongKind { column: "g".into(), expected: ColumnKind::Numeric })
        );
        assert!(matches!(frame.categorical("x"), Err(FrameError::WrongKind { .. })));
        assert_eq!(frame.column("nope"), Err(FrameError::MissingColumn("nope".into())));
        let split = frame.split("x", "g").expect("x split by g");
        assert_eq!(split, vec![("a", vec![1.0, 3.0]), ("b", vec![4.0])], "NaN rows are dropped");
    }

    #[test]
    fn bad_columns_are_errors_not_panics() {
        let mut frame = Frame::default().with_numeric("x", [1.0, 2.0]).expect("one numeric column");
        assert_eq!(
            frame.push_column("y", Column::Numeric(vec![1.0])),
            Err(FrameError::LengthMismatch { column: "y".into(), expected: 2, found: 1 })
        );
        assert_eq!(
            frame.push_column("x", Column::Numeric(vec![1.0, 2.0])),
            Err(FrameError::DuplicateColumn("x".into()))
        );
        assert_eq!(frame.names().count(), 1, "a failed push leaves the frame as it was");
        assert!(Frame::default().is_empty());
        let clash = Frame::from_columns([("x", Column::numeric([1.0])), ("y", Column::categorical(["a", "b"]))]);
        assert_eq!(clash, Err(FrameError::LengthMismatch { column: "y".into(), expected: 1, found: 2 }));
        assert!(!FrameError::DuplicateLevel("a".into()).to_string().is_empty());
    }

    fn live() -> Frame {
        Frame::default()
            .with_numeric("t", Vec::new())
            .and_then(|f| f.with_categorical("g", Vec::<&str>::new()))
            .expect("two empty columns")
    }

    /// Rows go on the end, each value into its column; new levels go last.
    #[test]
    fn rows_are_pushed_column_by_column() {
        let mut frame = live();
        frame.push_row(&[1.0.into(), "a".into()]).expect("the row fits the columns");
        frame.push_row(&[Value::Number(f64::NAN), Value::Category(None)]).expect("the row fits the columns");
        frame.extend_rows([[2.0.into(), "b".into()], [3.0.into(), "a".into()]]).expect("the rows fit the columns");
        assert_eq!(frame.len(), 4);
        assert_eq!(frame.numeric("t").map(|t| t[3]), Ok(3.0));
        let g = frame.categorical("g").expect("g is categorical");
        assert_eq!(g.levels(), ["a", "b"]);
        assert_eq!(g.codes(), [Some(0), None, Some(1), Some(0)]);
    }

    /// A row of the wrong length or with a value of the wrong kind is an error and changes
    /// nothing; in a batch, the rows before the bad one stay.
    #[test]
    fn bad_rows_are_typed_errors() {
        let mut frame = live();
        assert_eq!(frame.push_row(&[1.0.into()]), Err(FrameError::RowLength { expected: 2, found: 1 }));
        assert_eq!(
            frame.push_row(&["a".into(), "b".into()]),
            Err(FrameError::WrongKind { column: "t".into(), expected: ColumnKind::Numeric })
        );
        assert_eq!(
            frame.push_row(&[1.0.into(), 2.0.into()]),
            Err(FrameError::WrongKind { column: "g".into(), expected: ColumnKind::Categorical })
        );
        assert!(frame.is_empty());
        let rows: [&[Value<'_>]; 3] = [&[1.0.into(), "a".into()], &[2.0.into()], &[3.0.into(), "c".into()]];
        assert!(frame.extend_rows(rows).is_err());
        assert_eq!(frame.len(), 1, "the rows before the bad one are added, not those after");
        assert!(!FrameError::RowLength { expected: 2, found: 1 }.to_string().is_empty());
    }

    /// Past its most rows a frame drops the oldest; levels and their order stay, a level
    /// whose rows have all gone included, so every series keeps its colour.
    #[test]
    fn a_rolling_window_drops_the_oldest_and_keeps_the_levels() {
        let mut frame = live().with_max_rows(3);
        assert_eq!(frame.max_rows(), Some(3));
        for (t, g) in [(0.0, "a"), (1.0, "b"), (2.0, "c"), (3.0, "b"), (4.0, "c")] {
            frame.push_row(&[t.into(), g.into()]).expect("the row fits the columns");
        }
        assert_eq!(frame.numeric("t"), Ok(&[2.0, 3.0, 4.0][..]));
        let g = frame.categorical("g").expect("g is categorical");
        assert_eq!(g.levels(), ["a", "b", "c"], "a is gone from the rows, not from the levels");
        assert_eq!(g.codes(), [Some(2), Some(1), Some(2)]);
        frame.extend_rows((5..10).map(|t| [f64::from(t).into(), Value::from("a")])).expect("the rows fit the columns");
        assert_eq!(frame.numeric("t"), Ok(&[7.0, 8.0, 9.0][..]));
        assert_eq!(frame.categorical("g").map(|g| g.codes().to_vec()), Ok(vec![Some(0); 3]));
        frame.set_max_rows(Some(1));
        assert_eq!(frame.len(), 1, "a lower limit drops rows at once");
        frame.set_max_rows(None);
        frame.push_row(&[10.0.into(), "b".into()]).expect("the row fits the columns");
        assert_eq!(frame.len(), 2);
    }

    /// A column built with its levels given takes no new ones: a value outside them is missing.
    #[test]
    fn given_levels_stay_closed() {
        let ordered = Categorical::with_order(["b"], ["a", "b"]).expect("an order without repeats");
        let mut frame = Frame::from_columns([("g", Column::Categorical(ordered))]).expect("one categorical column");
        frame.push_row(&["z".into()]).expect("the row fits the column");
        frame.push_row(&["a".into()]).expect("the row fits the column");
        let g = frame.categorical("g").expect("g is categorical");
        assert_eq!(g.levels(), ["a", "b"]);
        assert_eq!(g.codes(), [Some(1), None, Some(0)]);
    }
}
