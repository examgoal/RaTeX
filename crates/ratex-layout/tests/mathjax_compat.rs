//! `Compat::MathJax` behavior. Expected widths are MathJax 3 SVG output
//! (tools/mathjax_compat), in em, for inline (text-style) math.

use std::cell::RefCell;
use std::rc::Rc;

use ratex_layout::{layout, to_display_list, LayoutOptions};
use ratex_parser::{parse_with_options, Compat, ParseOptions};
use ratex_types::{DisplayItem, MathStyle, TextMeasurer, TextMetrics, TextStyle};

fn options(compat: Compat) -> (ParseOptions, LayoutOptions) {
    (
        ParseOptions {
            compat,
            color_v2: compat.is_mathjax(),
        },
        LayoutOptions::default()
            .with_style(MathStyle::Text)
            .with_compat(compat),
    )
}

fn width(latex: &str, compat: Compat) -> f64 {
    let (parse_options, layout_options) = options(compat);
    let nodes =
        parse_with_options(latex, &parse_options).unwrap_or_else(|e| panic!("{latex}: {e}"));
    to_display_list(&layout(&nodes, &layout_options)).width
}

fn mj(latex: &str) -> f64 {
    width(latex, Compat::MathJax)
}

fn assert_close(actual: f64, expected: f64, latex: &str) {
    assert!(
        (actual - expected).abs() < 0.01,
        "{latex}: width {actual:.4}, expected {expected:.4}"
    );
}

#[test]
fn mathjax_only_syntax_parses() {
    for latex in [
        r"\int_\limits0^a x",
        r"\int_\limits\limits0^a x",
        r"\buildrel {top} \over \longrightarrow",
        r"\root 8 \of 5",
        r"{\left( {\sqrt 3 + \root 8 \of 5 } \right)^{256}}",
        r"\matrix{1 & 2 \cr 3 & 4}",
        r"\pmatrix{1 & 2 \cr 3 & 4}",
        r"\eqalign{a &= b \cr c &= d}",
        r"\begin{array}{left}a & b\end{array}",
        r"\begin{array}{r}a & b\end{array}",
        r"\require{cancel}\cancel{x}",
        r"\class{x}{y}+\style{color:red}{z}",
        r"\left[ {\begin{array}{*{20}{c}} a&b\\ c&d \end{array}} \right]",
        r"\mathop \smallint \limits_0^T f\left( t \right)dt",
        r"x^{{\raise0.5ex\hbox{$\scriptstyle 1$}\kern-0.1em/\kern-0.15em\lower0.25ex\hbox{$\scriptstyle 2$}}}",
    ] {
        let (parse_options, _) = options(Compat::MathJax);
        assert!(
            parse_with_options(latex, &parse_options).is_ok(),
            "MathJax mode should parse {latex}"
        );
    }
    // KaTeX mode keeps rejecting them
    let (katex, _) = options(Compat::KaTeX);
    assert!(parse_with_options(r"\int_\limits0^a x", &katex).is_err());
    assert!(parse_with_options(r"\root 8 \of 5", &katex).is_err());
    assert!(parse_with_options(r"\begin{array}{*{2}{c}}a&b\end{array}", &katex).is_err());
    assert!(parse_with_options(r"\mathop\smallint", &katex).is_err());
    assert!(parse_with_options(r"\raise1ex\hbox{x}", &katex).is_err());
}

#[test]
fn repeated_columns_are_written_out() {
    for (repeated, plain) in [
        ("*{20}{c}", "cc"),
        ("*2r", "rr"),
        ("|*{2}{c|}", "|c|c|"),
        ("*{1}{*{2}{l}}", "ll"),
        ("l*{0}{r}c", "lc"),
    ] {
        let array = |cols: &str| format!(r"\begin{{array}}{{{cols}}}1&22\\333&4\end{{array}}");
        assert_close(mj(&array(repeated)), mj(&array(plain)), repeated);
    }
    let (parse_options, _) = options(Compat::MathJax);
    for bad in [
        "*",
        "*{2}",
        "*{x}{c}",
        "*{999999999}{c}",
        "*{999}{*{999}{c}}",
    ] {
        let latex = format!(r"\begin{{array}}{{{bad}}}1\end{{array}}");
        assert!(parse_with_options(&latex, &parse_options).is_err(), "{bad}");
    }
}

#[test]
fn raise_and_lower_shift_the_next_box() {
    let (parse_options, layout_options) = options(Compat::MathJax);
    let size = |latex: &str| {
        let nodes = parse_with_options(latex, &parse_options).unwrap();
        let list = to_display_list(&layout(&nodes, &layout_options));
        (list.width, list.height, list.depth)
    };
    let (w, h, _) = size(r"\hbox{x}");
    for latex in [
        r"\raise1em\hbox{x}",
        r"\raise 1em\relax \hbox{x}",
        r"\lower-1em\hbox{x}",
    ] {
        let raised = size(latex);
        assert_close(raised.0, w, latex);
        assert_close(raised.1, h + 1.0, latex);
    }
    assert_close(size(r"\lower1em\hbox{x}").2, 1.0, "lower");
    // only the next box moves
    assert_close(
        size(r"\raise1em\hbox{x}+y").0,
        size(r"\hbox{x}+y").0,
        "width",
    );
    assert!(parse_with_options(r"\raise1em", &parse_options).is_err());
}

#[test]
fn plain_tex_root_is_an_indexed_square_root() {
    for (root, sqrt) in [
        (r"\root 8 \of 5", r"\sqrt[8]{5}"),
        (r"\root n \of {x+1}", r"\sqrt[n]{x+1}"),
        (r"\root{3}\of x", r"\sqrt[3]{x}"),
        (r"\root 3 \of {729 + qx} - 9", r"\sqrt[3]{729 + qx} - 9"),
        (r"\root 7 \of {\root 3 \of x}", r"\sqrt[7]{\sqrt[3]{x}}"),
    ] {
        assert_close(mj(root), mj(sqrt), root);
    }
    // a `]` in the index stays in the index
    assert!(mj(r"\root [a] \of x") > mj(r"\root a \of x"));
}

#[test]
fn limits_after_script_marker_match_plain_limits() {
    assert_close(
        mj(r"\int_\limits0^a x"),
        mj(r"\int\limits_0^a x"),
        r"\int_\limits0^a x",
    );
}

#[test]
fn fractions_follow_mathjax() {
    assert_close(mj(r"\frac{1}{2}"), 0.794, r"\frac{1}{2}");
    assert_close(mj(r"\dfrac{1}{2}"), 0.940, r"\dfrac{1}{2}");
    // no thin space around a bare fraction
    assert_close(mj(r"-\frac{1}{2}"), 1.572, r"-\frac{1}{2}");
    assert_close(mj(r"\frac{1}{2}."), 1.072, r"\frac{1}{2}.");
}

#[test]
fn boxes_roots_arrays_and_accents_follow_mathjax() {
    assert_close(mj(r"\boxed{x}"), 1.106, r"\boxed{x}");
    assert_close(mj(r"\sqrt[3]{9}"), mj(r"\sqrt{9}"), r"\sqrt[3]{9}");
    assert_close(mj(r"\begin{array}{cc}1&2\end{array}"), 2.0, "array cc");
    assert_close(
        mj(r"\begin{array}{|c|c|}1&2\end{array}"),
        3.0,
        "array |c|c|",
    );
    assert_close(mj(r"\vec{V}_1"), mj(r"V_1"), r"\vec{V}_1");
    // KaTeX mode keeps LaTeX's outer \arraycolsep
    assert_close(
        width(r"\begin{array}{cc}1&2\end{array}", Compat::KaTeX),
        3.0,
        "katex array",
    );
}

#[test]
fn font_switch_keeps_relation_spacing() {
    for compat in [Compat::KaTeX, Compat::MathJax] {
        assert_close(
            width(r"\mathrm{4:1}", compat),
            width("4:1", compat),
            r"\mathrm{4:1}",
        );
        assert_close(width(r"\mathrm{a=b}", compat), 2.39, r"\mathrm{a=b}");
    }
}

#[test]
fn color_v2_colors_only_the_argument() {
    let (parse_options, layout_options) = options(Compat::MathJax);
    let nodes = parse_with_options(r"\color{red}{x}+y", &parse_options).unwrap();
    let list = to_display_list(&layout(&nodes, &layout_options));
    let red = list
        .items
        .iter()
        .filter(|item| matches!(item, DisplayItem::GlyphPath { color, .. } if color.r == 1.0 && color.g == 0.0))
        .count();
    assert_eq!(red, 1);
}

/// Records each run and measures 0.5em per character.
struct Recorder(RefCell<Vec<(String, TextStyle)>>);

impl TextMeasurer for Recorder {
    fn measure(&self, text: &str, style: TextStyle) -> TextMetrics {
        self.0.borrow_mut().push((text.to_string(), style));
        TextMetrics {
            width: 0.5 * text.chars().count() as f64,
            height: 0.7,
            depth: 0.2,
        }
    }
}

#[test]
fn host_text_runs() {
    let recorder = Rc::new(Recorder(RefCell::new(Vec::new())));
    let (parse_options, layout_options) = options(Compat::MathJax);
    let layout_options = layout_options.with_text_measurer(recorder.clone());
    let nodes = parse_with_options(
        r"x^{\text{max}} = \text{कुल \textit{ऊर्जा} $E$ J}",
        &parse_options,
    )
    .unwrap();
    let list = to_display_list(&layout(&nodes, &layout_options));
    let runs: Vec<(String, TextStyle)> = recorder.0.borrow().clone();
    let italic = TextStyle {
        italic: true,
        ..TextStyle::default()
    };
    assert_eq!(
        runs,
        vec![
            ("max".to_string(), TextStyle::default()),
            ("कुल ".to_string(), TextStyle::default()),
            ("ऊर्जा".to_string(), italic),
            (" ".to_string(), TextStyle::default()),
            (" J".to_string(), TextStyle::default()),
        ]
    );
    let texts: Vec<_> = list
        .items
        .iter()
        .filter_map(|item| match item {
            DisplayItem::Text { text, scale, .. } => Some((text.as_str(), *scale)),
            _ => None,
        })
        .collect();
    assert_eq!(texts.len(), 5);
    // the superscript run is drawn at script size
    assert!(texts[0].1 < 0.8, "{texts:?}");
    assert!((texts[1].1 - 1.0).abs() < 1e-9, "{texts:?}");
}

/// `\mbox` and `\hbox` use the host's font like `\text`; in a script they
/// keep the text size.
#[test]
fn host_text_boxes() {
    for command in [r"\mbox", r"\hbox"] {
        let recorder = Rc::new(Recorder(RefCell::new(Vec::new())));
        let (parse_options, layout_options) = options(Compat::MathJax);
        let layout_options = layout_options.with_text_measurer(recorder.clone());
        let latex = format!(r"{command}{{यदि $x$}} \textbf{{a {command}{{ऊर्जा}}}}");
        let nodes = parse_with_options(&latex, &parse_options).unwrap();
        to_display_list(&layout(&nodes, &layout_options));
        let bold = TextStyle {
            bold: true,
            ..TextStyle::default()
        };
        assert_eq!(
            *recorder.0.borrow(),
            vec![
                ("यदि ".to_string(), TextStyle::default()),
                ("a ".to_string(), bold),
                ("ऊर्जा".to_string(), bold),
            ],
            "{command}"
        );
    }

    let recorder = Rc::new(Recorder(RefCell::new(Vec::new())));
    let (parse_options, layout_options) = options(Compat::MathJax);
    let layout_options = layout_options.with_text_measurer(recorder);
    let nodes = parse_with_options(r"x_{\mbox{max}}", &parse_options).unwrap();
    let list = to_display_list(&layout(&nodes, &layout_options));
    assert!(
        list.items.iter().any(|item| matches!(
            item,
            DisplayItem::Text { text, scale, .. } if text == "max" && (*scale - 1.0).abs() < 1e-9
        )),
        "{:?}",
        list.items
    );
}

/// What the app's old fallback renderer covered, so nothing needs it.
#[test]
fn exam_content_needs_no_fallback() {
    // each pair draws the same
    for (latex, same_as) in [
        (r"\text{Error (%)}", r"\text{Error (\%)}"),
        (r"\frac{\text{a % b}}{2}", r"\frac{\text{a \% b}}{2}"),
        (r"\mbox{5% \% 6%}x", r"\mbox{5\% \% 6\%}x"),
        (
            r"\cases{a & x>0 \cr b & x<0}",
            r"\begin{cases}a & x>0 \\ b & x<0\end{cases}",
        ),
        (r"a\mspace{3mu}b", r"a\mskip3mu b"),
        (r"\textdollar x", r"\$x"),
        // a cut-off delimiter is a dollar sign, a cut-off `\ ` a space
        (r"y=2$ and x", r"y=2\$ and x"),
        (r"$x \text{ for $y$}", r"\$x \text{ for $y$}"),
        ("E \\", r"E \ "),
        (
            r"\begin{array} & a & b\end{array}",
            r"\begin{array}{cc} a & b\end{array}",
        ),
        (
            r"\begin{array}{@{}l@{\quad}r}a & b\end{array}",
            r"\begin{array}{lr}a & b\end{array}",
        ),
        (
            r"\begin{array}{p{2cm}|>{\rm}c}a & b\end{array}",
            r"\begin{array}{l|c}a & b\end{array}",
        ),
        // no automatic equation numbers, but written ones stay
        (
            r"\begin{equation}a=b\end{equation}",
            r"\begin{equation*}a=b\end{equation*}",
        ),
        (
            r"\begin{align}a&=b\\c&=d\end{align}",
            r"\begin{align*}a&=b\\c&=d\end{align*}",
        ),
    ] {
        assert_close(mj(latex), mj(same_as), latex);
    }
    assert!(mj(r"\begin{align}a&=b\tag{1}\end{align}") > mj(r"\begin{align}a&=b\end{align}") + 1.0);
    assert_close(
        mj(r"\begin{eqnarray}a & = & b \\ c & = & d\end{eqnarray}"),
        mj(r"\begin{aligned}a & = b \\ c & = d\end{aligned}"),
        "eqnarray",
    );
    assert_close(
        mj(r"\begin{multline}a+b \\ c\end{multline}"),
        mj("a+b"),
        "multline",
    );
    assert_close(
        mj(r"\begin{tabular}{|c|c|}\hline Time & $x_1$ \\ \hline\end{tabular}"),
        mj(r"\begin{array}{|c|c|}\hline \text{Time} & x_1 \\ \hline\end{array}"),
        "tabular",
    );
    // `%` still starts a comment in math
    assert_close(mj("a % b"), mj("a"), "a % b");

    let (parse_options, layout_options) = options(Compat::MathJax);
    let rules = |latex: &str| {
        let nodes = parse_with_options(latex, &parse_options).unwrap();
        let list = to_display_list(&layout(&nodes, &layout_options));
        let lines = |item: &&DisplayItem| matches!(item, DisplayItem::Line { .. });
        list.items.iter().filter(lines).count()
    };
    // a sum written out: the rule sits in the row's second cell
    assert_eq!(
        rules(r"\begin{aligned}& 1.10\\& \hline 1.11\end{aligned}"),
        1
    );
    assert_eq!(rules(r"\begin{aligned}& 1.10\\& 1.11\end{aligned}"), 0);

    let (katex, _) = options(Compat::KaTeX);
    for latex in [
        "x$",
        r"\begin{tabular}{c}a\end{tabular}",
        r"\begin{eqnarray}a\end{eqnarray}",
        r"\begin{array}{p{2cm}}a\end{array}",
        r"\cases{a}",
        "E \\",
    ] {
        assert!(parse_with_options(latex, &katex).is_err(), "{latex}");
    }
    assert!(
        width(r"\begin{equation}a=b\end{equation}", Compat::KaTeX)
            > width(r"\begin{equation*}a=b\end{equation*}", Compat::KaTeX) + 1.0
    );
}

#[test]
fn unbalanced_text_braces_do_not_panic() {
    let (parse_options, _) = options(Compat::MathJax);
    for latex in [
        r"\text{a %",
        r"\text{a \",
        r"\text",
        r"\text{%}}",
        "\\\u{915}\\text {%}",
        r"\text{{%}",
    ] {
        let _ = parse_with_options(latex, &parse_options);
    }
}

#[test]
fn special_characters_are_literal_in_text() {
    for (latex, same_as) in [
        (r"\text{Mg(OH)_2}", r"\text{Mg(OH)\_2}"),
        (r"\text{POS & COS #1}", r"\text{POS \& COS \#1}"),
        (r"\textbf{a^b}", r"\textbf{a\textasciicircum b}"),
        (r"\text{a \textit{b_c} d_e}", r"\text{a \textit{b\_c} d\_e}"),
        (r"\begin{array}{c}\text{a & b}\end{array}", r"\text{a \& b}"),
        // math inside the text is still math
        (
            r"\text{if $x_1^2$ or \(y_2\)}",
            r"\text{if }x_1^2\text{ or }y_2",
        ),
        (
            r"\text{a_b $\frac{x_1}{y_2}$ c_d}",
            r"\text{a\_b }\tfrac{x_1}{y_2}\text{ c\_d}",
        ),
        (r"\frac{x_1}{\text{a_b}}", r"\frac{x_1}{\text{a\_b}}"),
        (r"\mathrm{H_2O}", r"\mathrm{H}_2\mathrm{O}"),
        // a math symbol in text, instead of rejecting the formula
        (r"\text{\pi}", r"\pi"),
        (r"5 \* 6", r"5 * 6"),
    ] {
        assert_close(mj(latex), mj(same_as), latex);
    }
    let (katex, _) = options(Compat::KaTeX);
    assert!(parse_with_options(r"\text{a_b}", &katex).is_err());
}

#[test]
fn mathtype_equilibrium_arrow_parses() {
    let arrow = r"\mathbin{\lower.3ex\hbox{$\buildrel\textstyle\rightarrow\over {\smash{\leftarrow}\vphantom{_{\vbox to.5ex{\vss}}}}$}}";
    assert_close(mj(arrow), mj(r"\rightarrow"), arrow);
    assert_close(mj(r"\vbox{ab}"), mj(r"\hbox{ab}"), r"\vbox{ab}");
    assert_close(mj(r"\vbox to 2pt{ \vfill }"), 0.0, "strut");
}

/// Exam content has formulas with a brace too few or too many.
#[test]
fn unbalanced_braces_are_put_back() {
    for (latex, same_as) in [
        (r"{{\sec ^{ - 1}}", r"{\sec ^{ - 1}}"),
        (
            r"\left( {{{a \over l}} \right)S",
            r"\left( {{a \over l}} \right)S",
        ),
        (r"x^2}", r"x^2"),
        (
            r"\begin{matrix}{a & b\end{matrix}",
            r"\begin{matrix}{a} & b\end{matrix}",
        ),
    ] {
        let (parse_options, _) = options(Compat::MathJax);
        // the brace may be put back where it doesn't help: then the error stays
        if parse_with_options(latex, &parse_options).is_ok() {
            assert_close(mj(latex), mj(same_as), latex);
        } else {
            assert!(latex.contains('&'), "{latex}");
        }
    }
    let (parse_options, _) = options(Compat::MathJax);
    // other errors are still errors
    for latex in [r"\undefined{x", r"\frac{a", r"\left( x", r"\begin{matrix}a"] {
        assert!(
            parse_with_options(latex, &parse_options).is_err(),
            "{latex}"
        );
    }
    let (katex, _) = options(Compat::KaTeX);
    assert!(parse_with_options(r"{{\sec x}", &katex).is_err());
}
