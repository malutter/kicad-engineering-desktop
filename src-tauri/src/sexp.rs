// S-Ausdrücke der KiCad-Dateien als Baum lesen und schreiben (PCB-Design: schdraw.rs, board.rs, design.rs).
// Zahlen und Kennwörter bleiben im Wortlaut erhalten, damit sich an unveränderten Teilen einer Datei nichts ändert.

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Atom(String),
    Str(String),
    List(Vec<Node>),
}

use Node::{Atom, List, Str};

pub fn parse(t: &str) -> Result<Node, String> {
    let b = t.trim_start_matches('\u{feff}').as_bytes();
    let mut stack: Vec<Vec<Node>> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            c if c.is_ascii_whitespace() => i += 1,
            b'(' => {
                if stack.len() > 200 {
                    return Err("Die Datei ist zu tief verschachtelt.".into());
                }
                stack.push(Vec::new());
                i += 1;
            }
            b')' => {
                let l = List(stack.pop().ok_or("Die Datei ist beschädigt (Klammer zu viel).")?);
                i += 1;
                match stack.last_mut() {
                    Some(p) => p.push(l),
                    None => return Ok(l),
                }
            }
            b'"' => {
                i += 1;
                let mut out = Vec::new();
                loop {
                    match b.get(i) {
                        None => return Err("Die Datei ist beschädigt (Text ohne Ende).".into()),
                        Some(b'"') => break,
                        Some(b'\\') => {
                            i += 1;
                            match b.get(i) {
                                Some(b'n') => out.push(b'\n'),
                                Some(b'r') => out.push(b'\r'),
                                Some(b't') => out.push(b'\t'),
                                Some(c) => out.push(*c),
                                None => return Err("Die Datei ist beschädigt (Text ohne Ende).".into()),
                            }
                        }
                        Some(c) => out.push(*c),
                    }
                    i += 1;
                }
                i += 1;
                stack.last_mut().ok_or("Keine KiCad-Datei.")?.push(Str(String::from_utf8_lossy(&out).into_owned()));
            }
            _ => {
                let s = i;
                while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'(' && b[i] != b')' {
                    i += 1;
                }
                stack.last_mut().ok_or("Keine KiCad-Datei.")?.push(Atom(String::from_utf8_lossy(&b[s..i]).into_owned()));
            }
        }
    }
    Err("Die Datei ist unvollständig.".into())
}

pub fn quote(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

// Zahl wie in KiCad-Dateien: höchstens vier Nachkommastellen, keine Nullen am Ende
pub fn num(v: f64) -> String {
    let s = format!("{:.4}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" { "0".into() } else { s.into() }
}

impl Node {
    // Text aus einer Vorlage; nur für feste Bausteine des Programms
    pub fn of(t: &str) -> Node {
        parse(t).unwrap_or_else(|e| panic!("{}: {}", e, t))
    }

    pub fn list(&self) -> &[Node] {
        match self {
            List(v) => v,
            _ => &[],
        }
    }

    pub fn list_mut(&mut self) -> Option<&mut Vec<Node>> {
        match self {
            List(v) => Some(v),
            _ => None,
        }
    }

    pub fn text(&self) -> &str {
        match self {
            Atom(s) | Str(s) => s,
            List(_) => "",
        }
    }

    pub fn head(&self) -> &str {
        match self.list().first() {
            Some(Atom(s)) => s,
            _ => "",
        }
    }

    pub fn is(&self, h: &str) -> bool {
        self.head() == h
    }

    // n-tes Element nach dem Kopf
    pub fn arg(&self, n: usize) -> &str {
        self.list().get(n + 1).map(|x| x.text()).unwrap_or("")
    }

    pub fn f(&self, n: usize) -> f64 {
        self.arg(n).parse().ok().filter(|v: &f64| v.is_finite()).unwrap_or(0.0)
    }

    pub fn all<'a>(&'a self, h: &'a str) -> impl Iterator<Item = &'a Node> + 'a {
        self.list().iter().filter(move |n| n.is(h))
    }

    pub fn get(&self, h: &str) -> Option<&Node> {
        self.list().iter().find(|n| n.is(h))
    }

    pub fn get_mut(&mut self, h: &str) -> Option<&mut Node> {
        self.list_mut()?.iter_mut().find(|n| n.is(h))
    }

    // erstes Argument der Unterliste h
    pub fn val(&self, h: &str) -> &str {
        self.get(h).map(|n| n.arg(0)).unwrap_or("")
    }

    pub fn flag(&self, h: &str) -> bool {
        self.list().iter().any(|n| matches!(n, Atom(a) if a == h)) || self.get(h).is_some_and(|n| n.arg(0) != "no")
    }

    pub fn prop(&self, name: &str) -> Option<&str> {
        self.all("property").find(|p| p.arg(0) == name).map(|p| p.arg(1))
    }

    pub fn set_prop(&mut self, name: &str, value: &str) -> bool {
        let Some(v) = self.list_mut() else { return false };
        for p in v.iter_mut().filter(|p| p.is("property") && p.arg(0) == name) {
            if let Some(x) = p.list_mut().and_then(|l| l.get_mut(2)) {
                *x = Str(value.into());
                return true;
            }
        }
        false
    }

    // Unterliste ersetzen oder anhängen
    pub fn put(&mut self, n: Node) {
        let h = n.head().to_string();
        if let Some(v) = self.list_mut() {
            match v.iter_mut().find(|x| x.is(&h)) {
                Some(x) => *x = n,
                None => v.push(n),
            }
        }
    }

    pub fn push(&mut self, n: Node) {
        if let Some(v) = self.list_mut() {
            v.push(n);
        }
    }

    pub fn write(&self) -> String {
        let mut o = String::new();
        self.out(0, &mut o);
        o.push('\n');
        o
    }

    fn out(&self, depth: usize, o: &mut String) {
        match self {
            Atom(s) => o.push_str(s),
            Str(s) => o.push_str(&quote(s)),
            List(v) => {
                o.push('(');
                let mut broken = false;
                for (i, n) in v.iter().enumerate() {
                    if matches!(n, List(_)) {
                        o.push('\n');
                        o.extend(std::iter::repeat_n('\t', depth + 1));
                        broken = true;
                    } else if i > 0 {
                        o.push(' ');
                    }
                    n.out(depth + 1, o);
                }
                if broken {
                    o.push('\n');
                    o.extend(std::iter::repeat_n('\t', depth));
                }
                o.push(')');
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_the_same_tree() {
        let t = "(a (b \"x \\\"y\\\" \\\\ z\") (at 1.270 -0 90) (hide yes)\n hide (c))";
        let n = parse(t).unwrap();
        assert_eq!(parse(&n.write()).unwrap(), n);
        assert_eq!(n.val("b"), "x \"y\" \\ z");
        assert_eq!(n.get("at").unwrap().arg(0), "1.270");
        assert!(n.flag("hide"));
        assert!(parse("(a (b)").is_err() && parse("a").is_err() && parse("(a \"b").is_err());
        assert_eq!((num(-0.00001), num(2.50), num(100.0)), ("0".into(), "2.5".into(), "100".into()));
    }
}
