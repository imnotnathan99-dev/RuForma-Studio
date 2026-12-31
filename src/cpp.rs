//! A small C++ modeling dialect. Translate only in memory into the same limited
//! VM as script. No compiler, dynamic loading, native memory access or I/O.
use serde_json::Value;
type R<T> = Result<T, String>;
fn tokens(s: &str) -> R<Vec<String>> {
    let mut it = s.chars().peekable();
    let mut v = Vec::new();
    while let Some(c) = it.next() {
        if c.is_whitespace() {
            continue;
        }
        if c == '/' && it.peek() == Some(&'/') {
            it.by_ref().take_while(|&x| x != '\n').for_each(drop);
            continue;
        }
        if c == '/' && it.peek() == Some(&'*') {
            it.next();
            loop {
                match it.next() {
                    Some('*') if it.peek() == Some(&'/') => {
                        it.next();
                        break;
                    }
                    None => return Err("Unclosed comment".into()),
                    _ => {}
                }
            }
            continue;
        }
        let mut t = c.to_string();
        if c == '"' {
            loop {
                let x = it.next().ok_or("Unclosed string")?;
                t.push(x);
                if x == '"' {
                    break;
                }
                if x == '\\' {
                    t.push(it.next().ok_or("Incomplete escape")?)
                }
            }
        } else if c.is_ascii_alphabetic() || c == '_' {
            while let Some(x) = it.next_if(|x| x.is_ascii_alphanumeric() || *x == '_') {
                t.push(x)
            }
        } else if c.is_ascii_digit() || c == '.' && it.peek().is_some_and(char::is_ascii_digit) {
            if c == '.' {
                t.insert(0, '0')
            }
            while let Some(x) = it.next_if(|x| x.is_ascii_digit() || *x == '.') {
                t.push(x)
            }
            if t.ends_with('.') {
                t.push('0')
            }
            if it.next_if(|x| matches!(x, 'e' | 'E')).is_some() {
                t.push('e');
                if let Some(x) = it.next_if(|x| matches!(x, '+' | '-')) {
                    t.push(x)
                }
                while let Some(x) = it.next_if(char::is_ascii_digit) {
                    t.push(x)
                }
            }
            if it.next_if(|x| matches!(x, 'f' | 'F')).is_some() && !t.contains(['.', 'e']) {
                t.push_str(".0")
            }
        } else if matches!(c, '#' | '\u{60}' | '$') {
            return Err("No headers, macros or native code. Use void build(){ ... }.".into());
        } else if let Some(x) = it.next_if(|x| {
            matches!(
                (c, *x),
                ('+', '+')
                    | (':', ':')
                    | ('&', '&')
                    | ('|', '|')
                    | ('!' | '<' | '>' | '=' | '+' | '-' | '*' | '/', '=')
            )
        }) {
            t.push(x)
        }
        v.push(t);
    }
    Ok(v)
}
fn lower(s: &str) -> R<String> {
    if s.len() > 120000 {
        return Err("C++ model exceeds 120 KB".into());
    }
    let v = tokens(s)?;
    let mut a = v.iter().map(String::as_str).collect::<Vec<_>>();
    if a.starts_with(&["void", "build", "(", ")", "{"]) && a.last() == Some(&"}") {
        a.pop();
        a.drain(..5);
    }
    let mut ts = &a[..];
    let mut body = String::new();
    let mut braces = Vec::new();
    let mut prev = "";
    while let Some((&x, rest)) = ts.split_first() {
        ts = rest;
        let value = match x {
            "std" if ts.first() == Some(&"::") => {
                ts = &ts[1..];
                continue;
            }
            "constexpr" | "const" => continue,
            "int" | "float" | "auto" | "double" | "bool" | "string" => "let",
            "M_PI" => "3.141592653589793",
            "for" => {
                let ["(", "int", i, "=", start, ";", j, op, end, ";", p, q, ")", "{", tail @ ..] =
                    ts
                else {
                    return Err("Use for(int i=0;i<N;++i){ ... } with a single upper bound".into());
                };
                if i != j
                    || !((*p == "++" && q == i) || (*q == "++" && p == i))
                    || !matches!(*op, "<" | "<=")
                {
                    return Err("Use an increasing integer loop".into());
                }
                ts = tail;
                braces.push(false);
                body.push_str(&format!(
                    " for {i} in {start} ..{} {end} {{ ",
                    if *op == "<=" { "=" } else { "" }
                ));
                prev = "{";
                continue;
            }
            "{" => {
                let list = matches!(prev, "(" | "," | "=" | "[");
                braces.push(list);
                if list {
                    "["
                } else {
                    "{"
                }
            }
            "}" => {
                if braces.pop().ok_or("Extra closing brace")? {
                    "]"
                } else {
                    "}"
                }
            }
            _ => x,
        };
        body.push_str(value);
        body.push(' ');
        prev = value;
    }
    if !braces.is_empty() {
        return Err("Missing closing brace".into());
    }
    Ok(body)
}
pub fn run(s: &str, scene: &Value) -> R<(Vec<Value>, String)> {
    let mut src = String::new();
    for (fun, shape) in [
        ("box", "Cube"),
        ("sphere", "UvSphere"),
        ("cylinder", "Cylinder"),
        ("cone", "Cone"),
        ("torus", "Torus"),
        ("capsule", "Capsule"),
    ] {
        src += &format!(
            r#"fn {fun}(n,x,y,z,w,d,h,c){{step(#{{op:"add",shape:"{shape}",name:n,position:[x,y,z],size:[w,d,h],color:c}});}}"#
        );
    }
    src += r#"fn mesh(n,v,f,c){step(#{op:"mesh",name:n,vertices:v,faces:f,color:c});}
    fn rotate(n,x,y,z){step(#{op:"edit",object:n,rotation:[x,y,z]});}
    fn motion(n,k,t){step(#{op:"motion",object:n,motion:k,end:t});}
    "#;
    src += &lower(s)?;
    crate::craft::script(&src, scene).map_err(|e| format!("C++ modeling subset: {e}"))
}
#[test]
fn studio_cpp() {
    let (v,_)=run(r##"void build(){ const int N=4; for(int i=0;i<N;++i){ double a=2.0f*M_PI*i/N; box("R",std::cos(a),sin(a),1,1,1,2,"#556677"); } mesh("S",{{0,0,0},{1,0,0},{0,1,0}},{{0,1,2}},"#ffffff"); }"##,&Value::Null).unwrap();
    assert_eq!(v.len(), 5);
    assert_eq!(v[4]["faces"][0][2], 2);
    assert!(run("#include <fstream>", &Value::Null).is_err());
}

#[test]
fn studio_cpp_mcp() {
    use crate::{agent, editor::Editor, scene::*};
    use serde_json::json;
    let mut ed = Editor::new(Scene {
        language: Language::Cpp,
        ..Default::default()
    });
    let program = r##"void build(){box("Fin",0,0,1,1,1,2,"#ffae22");motion("Fin","Bob",1.0);}"##;
    agent::run(&mut ed, "cpp", &json!({"code":program,"look":false})).unwrap();
    assert_eq!(ed.scene.objects.len(), 1);
    assert!(ed.scene.objects[0].keys.len() > 1);
    let n = ed.scene.objects[0].keys.len();
    agent::run(&mut ed,"build",&json!({"steps":[{"op":"animate","object":"Fin","merge":true,"keys":[{"time":2,"move":[0,1,0]}]}],"look":false})).unwrap();
    assert_eq!(ed.scene.objects[0].keys.len(), n + 1);
    let bad = r##"box("X",0,0,0,1,1,1,"#ff1111");rotate("Missing",0,1,0);"##;
    assert!(agent::run(&mut ed, "script", &json!({"code":bad,"look":false})).is_err());
    assert_eq!(ed.scene.objects.len(), 1);
}
