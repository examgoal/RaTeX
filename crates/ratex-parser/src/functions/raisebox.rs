use std::collections::HashMap;

use crate::error::{ParseError, ParseResult};
use crate::functions::{define_function_full, ArgType, FunctionContext, FunctionSpec};
use crate::parse_node::ParseNode;

pub fn register(map: &mut HashMap<&'static str, FunctionSpec>) {
    define_function_full(
        map,
        &["\\raisebox"],
        "raisebox",
        2,
        0,
        Some(vec![ArgType::Size, ArgType::HBox]),
        false,
        true,
        true,
        false,
        false,
        handle_raisebox,
    );

    // Plain TeX's `\raise<size><box>` and `\lower<size><box>`. MathJax mode
    // maps the commands to these names; KaTeX has neither.
    define_function_full(
        map,
        &["\\mathjax@raise", "\\mathjax@lower"],
        "raisebox",
        1,
        0,
        Some(vec![ArgType::Size]),
        false,
        true,
        true,
        false,
        false,
        handle_raise_lower,
    );
}

/// Shifts whatever follows the size, as MathJax does (TeX wants a box there).
fn handle_raise_lower(
    ctx: &mut FunctionContext,
    args: Vec<ParseNode>,
    _opt_args: Vec<Option<ParseNode>>,
) -> ParseResult<ParseNode> {
    let lower = ctx.func_name == "\\mathjax@lower";
    let command = if lower { "\\lower" } else { "\\raise" };
    let Some(ParseNode::Size { value: mut dy, .. }) = args.into_iter().next() else {
        return Err(ParseError::msg(format!("Expected size for {command}")));
    };
    if lower {
        dy.number = -dy.number;
    }
    // `\raise.5ex\relax\hbox{…}`: \relax only ends the size
    ctx.parser.consume_spaces()?;
    while ctx.parser.fetch()?.text == "\\relax" {
        ctx.parser.consume();
        ctx.parser.consume_spaces()?;
    }
    let body = ctx
        .parser
        .parse_structural_group("atom", None)?
        .ok_or_else(|| ParseError::msg(format!("Expected a box after {command}")))?;

    Ok(ParseNode::RaiseBox {
        mode: ctx.parser.mode,
        dy,
        body: Box::new(body),
        loc: None,
    })
}

fn handle_raisebox(
    ctx: &mut FunctionContext,
    args: Vec<ParseNode>,
    _opt_args: Vec<Option<ParseNode>>,
) -> ParseResult<ParseNode> {
    let mut args = args.into_iter();
    let dy = match args.next() {
        Some(ParseNode::Size { value, .. }) => value,
        _ => return Err(ParseError::msg("Expected size for \\raisebox")),
    };
    let body = args.next().unwrap();

    Ok(ParseNode::RaiseBox {
        mode: ctx.parser.mode,
        dy,
        body: Box::new(body),
        loc: None,
    })
}
