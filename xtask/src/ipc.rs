use anyhow::{bail, ensure, Context, Result};
use regex::Regex;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
use syn::{Attribute, Fields, FnArg, GenericArgument, Item, Pat, PathArguments, ReturnType, Type};

const RUST: &str = "src-tauri/src";
const OUTPUT: &str = "src/services/generated.ts";

type Key = (String, String);

struct Contract {
    definitions: BTreeMap<Key, Item>,
    exported: BTreeMap<Key, String>,
}

#[derive(Default)]
struct Serde {
    rename: Option<String>,
    rename_all: Option<String>,
    skip: bool,
    omit_none: bool,
    default: bool,
    from: Option<String>,
    into: Option<String>,
}

fn serde(attrs: &[Attribute]) -> Result<Serde> {
    let mut result = Serde::default();
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("serde")) {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("rename") {
                result.rename = Some(meta.value()?.parse::<syn::LitStr>()?.value());
            } else if meta.path.is_ident("rename_all") {
                result.rename_all = Some(meta.value()?.parse::<syn::LitStr>()?.value());
            } else if meta.path.is_ident("skip") {
                result.skip = true;
            } else if meta.path.is_ident("skip_serializing_if") {
                let rule = meta.value()?.parse::<syn::LitStr>()?.value();
                match rule.as_str() {
                    "Option::is_none" => result.omit_none = true,
                    "std::ops::Not::not" => result.default = true,
                    _ => return Err(meta.error("unsupported omission rule")),
                }
            } else if meta.path.is_ident("default") {
                result.default = true;
                if meta.input.peek(syn::Token![=]) {
                    let _: syn::LitStr = meta.value()?.parse()?;
                }
            } else if meta.path.is_ident("from") {
                result.from = Some(meta.value()?.parse::<syn::LitStr>()?.value());
            } else if meta.path.is_ident("into") {
                result.into = Some(meta.value()?.parse::<syn::LitStr>()?.value());
            } else if !meta.path.is_ident("deny_unknown_fields") {
                return Err(meta.error("unsupported IPC serde attribute"));
            }
            Ok(())
        })?;
    }
    Ok(result)
}

fn camel_case(name: &str) -> String {
    let mut pieces = name.split('_');
    let mut out = pieces.next().unwrap_or("").to_owned();
    for part in pieces {
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            out.extend(first.to_uppercase());
        }
        out.push_str(chars.as_str());
    }
    out
}

fn segment(ty: &Type) -> Option<&syn::PathSegment> {
    match ty {
        Type::Path(path) => path.path.segments.last(),
        _ => None,
    }
}

fn arguments(segment: &syn::PathSegment) -> impl Iterator<Item = &Type> {
    let values = match &segment.arguments {
        PathArguments::AngleBracketed(args) => Some(args.args.iter()),
        _ => None,
    };
    values.into_iter().flatten().filter_map(|arg| match arg {
        GenericArgument::Type(ty) => Some(ty),
        _ => None,
    })
}

impl Contract {
    fn ty(&mut self, ty: &Type, module: &str) -> Result<String> {
        if let Type::Reference(reference) = ty {
            return self.ty(&reference.elem, module);
        }
        if let Type::Tuple(tuple) = ty {
            let parts = tuple
                .elems
                .iter()
                .map(|ty| self.ty(ty, module))
                .collect::<Result<Vec<_>>>()?;
            return Ok(if parts.is_empty() {
                "void".into()
            } else {
                format!("[{}]", parts.join(", "))
            });
        }
        let Type::Path(path) = ty else {
            bail!("unsupported IPC Rust type");
        };
        let segment = path.path.segments.last().context("empty Rust type path")?;
        let name = segment.ident.to_string();
        let mut args = arguments(segment);
        Ok(match name.as_str() {
            "String" | "str" => "string".into(),
            "bool" => "boolean".into(),
            "u8" | "u16" | "u32" | "u64" | "usize" | "i32" | "f64" => "number".into(),
            "Response"
                if path
                    .path
                    .segments
                    .first()
                    .is_some_and(|part| part.ident == "tauri") =>
            {
                "ArrayBuffer".into()
            }
            "Result" => self.ty(args.next().context("missing Result payload")?, module)?,
            "Option" => format!(
                "{} | null",
                self.ty(args.next().context("missing Option payload")?, module)?
            ),
            "Vec" => format!(
                "Array<{}>",
                self.ty(args.next().context("missing Vec payload")?, module)?
            ),
            _ => {
                let qualifier = path
                    .path
                    .segments
                    .iter()
                    .rev()
                    .nth(1)
                    .map(|part| part.ident.to_string());
                let local = (
                    qualifier.clone().unwrap_or_else(|| module.to_owned()),
                    name.clone(),
                );
                let key = if self.definitions.contains_key(&local) {
                    local
                } else {
                    ensure!(qualifier.is_none(), "unknown IPC type {local:?}");
                    let mut matches = self
                        .definitions
                        .keys()
                        .filter(|(_, candidate)| candidate == &name);
                    let key = matches
                        .next()
                        .with_context(|| format!("unknown IPC type {name}"))?
                        .clone();
                    ensure!(matches.next().is_none(), "ambiguous IPC type {name}");
                    key
                };
                self.export(&key)?
            }
        })
    }

    fn export(&mut self, key: &Key) -> Result<String> {
        let (module, name) = key;
        let exported = format!(
            "{}{}",
            module
                .split('_')
                .map(|word| {
                    let mut chars = word.chars();
                    chars
                        .next()
                        .into_iter()
                        .flat_map(char::to_uppercase)
                        .collect::<String>()
                        + chars.as_str()
                })
                .collect::<String>(),
            name
        );
        if self.exported.contains_key(key) {
            return Ok(exported);
        }
        self.exported.insert(key.clone(), String::new());
        let item = self
            .definitions
            .get(key)
            .context("missing IPC declaration")?
            .clone();
        let rhs = match item {
            Item::Struct(item) => {
                ensure!(item.generics.params.is_empty(), "generic IPC type {name}");
                let container = serde(&item.attrs)?;
                if let Some(wire_type) = container.from.or_else(|| container.into.clone()) {
                    if let Some(into) = container.into {
                        ensure!(wire_type == into, "asymmetric IPC conversion on {name}");
                    }
                    let wire: Type = syn::parse_str(&wire_type)
                        .with_context(|| format!("invalid IPC conversion on {name}"))?;
                    let rhs = self.ty(&wire, module)?;
                    self.exported.insert(key.clone(), format!("export type {exported} = {rhs};\n\n"));
                    return Ok(exported);
                }
                let Fields::Named(fields) = item.fields else {
                    bail!("unsupported IPC struct {name}");
                };
                let mut out = String::from("{\n");
                for field in fields.named {
                    let attrs = serde(&field.attrs)?;
                    if attrs.skip {
                        continue;
                    }
                    let raw = field.ident.context("unnamed IPC field")?.to_string();
                    let field_name = match (attrs.rename, container.rename_all.as_deref()) {
                        (Some(rename), _) => rename,
                        (None, Some("camelCase")) => camel_case(&raw),
                        (None, None) => raw,
                        _ => bail!("unsupported field casing on {name}"),
                    };
                    let optional = attrs.default || attrs.omit_none;
                    let ty = self.ty(&field.ty, module)?;
                    let ty = if attrs.omit_none {
                        ty.strip_suffix(" | null")
                            .context("omission requires Option")?
                    } else {
                        &ty
                    };
                    out.push_str(&format!(
                        "  {field_name}{}: {ty};\n",
                        if optional { "?" } else { "" }
                    ));
                }
                out.push('}');
                out
            }
            Item::Enum(item) => {
                let container = serde(&item.attrs)?;
                let mut variants = Vec::new();
                for variant in item.variants {
                    ensure!(
                        matches!(variant.fields, Fields::Unit),
                        "unsupported IPC enum {name}"
                    );
                    let attrs = serde(&variant.attrs)?;
                    if attrs.skip {
                        continue;
                    }
                    let raw = variant.ident.to_string();
                    let variant = match (attrs.rename, container.rename_all.as_deref()) {
                        (Some(rename), _) => rename,
                        (None, Some("lowercase")) => raw.to_lowercase(),
                        (None, None) => raw,
                        _ => bail!("unsupported variant casing on {name}"),
                    };
                    variants.push(serde_json::to_string(&variant)?);
                }
                variants.join(" | ")
            }
            _ => bail!("unsupported declaration {name}"),
        };
        self.exported
            .insert(key.clone(), format!("export type {exported} = {rhs};\n\n"));
        Ok(exported)
    }
}

pub fn run(check: bool) -> Result<()> {
    let mut contract = Contract {
        definitions: BTreeMap::new(),
        exported: BTreeMap::new(),
    };
    let mut functions = BTreeMap::new();
    let mut defined = BTreeSet::new();
    for path in crate::files_under(Path::new(RUST))? {
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let module = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .context("invalid Rust filename")?;
        let module = if module == "mod" {
            path.parent()
                .and_then(Path::file_name)
                .and_then(|name| name.to_str())
                .context("unnamed module")?
        } else {
            module
        };
        let items = syn::parse_file(&fs::read_to_string(&path)?)
            .with_context(|| format!("parse {}", path.display()))?
            .items;
        for item in items {
            match item {
                Item::Fn(item)
                    if item.attrs.iter().any(|attr| {
                        attr.path().is_ident("command")
                            || attr
                                .path()
                                .segments
                                .iter()
                                .map(|part| part.ident.to_string())
                                .eq(["tauri".to_owned(), "command".to_owned()])
                    }) =>
                {
                    let name = item.sig.ident.to_string();
                    defined.insert((module.to_owned(), name.clone()));
                    ensure!(
                        functions.insert(name, item.sig).is_none(),
                        "duplicate IPC handler"
                    );
                }
                Item::Struct(ref entry) => {
                    contract
                        .definitions
                        .insert((module.to_owned(), entry.ident.to_string()), item);
                }
                Item::Enum(ref entry) => {
                    contract
                        .definitions
                        .insert((module.to_owned(), entry.ident.to_string()), item);
                }
                _ => {}
            }
        }
    }
    check_commands(&defined)?;
    let mut handlers = String::from("export interface Commands {\n");
    for (name, signature) in functions {
        let mut fields = Vec::new();
        for arg in signature.inputs {
            let FnArg::Typed(arg) = arg else {
                bail!("unsupported receiver in {name}");
            };
            if segment(&arg.ty).is_some_and(|part| {
                matches!(
                    part.ident.to_string().as_str(),
                    "State" | "AppHandle" | "WebviewWindow"
                )
            }) {
                continue;
            }
            let Pat::Ident(field) = arg.pat.as_ref() else {
                bail!("unsupported argument in {name}");
            };
            let optional = segment(&arg.ty).is_some_and(|part| part.ident == "Option");
            let ty = contract
                .ty(&arg.ty, "")
                .with_context(|| format!("{name} argument {}", field.ident))?;
            fields.push(format!(
                "{}{}: {ty}",
                camel_case(&field.ident.to_string()),
                if optional { "?" } else { "" }
            ));
        }
        let args = if fields.is_empty() {
            "undefined".into()
        } else {
            format!("{{ {} }}", fields.join("; "))
        };
        let result = match signature.output {
            ReturnType::Default => "void".into(),
            ReturnType::Type(_, ty) => contract
                .ty(&ty, "")
                .with_context(|| format!("{name} response"))?,
        };
        handlers.push_str(&format!(
            "  {name}: {{ args: {args}; result: {result} }};\n"
        ));
    }
    handlers.push_str("}\n");
    let result = format!(
        "// Generated by termix-xtask generate-ipc. Edit the Rust types instead.\n\n{}{handlers}",
        contract.exported.into_values().collect::<String>()
    );
    if check {
        ensure!(
            fs::read_to_string(OUTPUT)?.replace("\r\n", "\n") == result,
            "IPC bindings changed. Run cargo run --manifest-path xtask/Cargo.toml -- generate-ipc"
        );
    } else {
        fs::write(OUTPUT, result)?;
    }
    println!(
        "Verified {} IPC commands, permissions and frontend services",
        defined.len()
    );
    Ok(())
}

fn check_commands(defined: &BTreeSet<Key>) -> Result<()> {
    let refs = Regex::new(r"commands::(\w+)::(\w+)")?;
    let registered = refs
        .captures_iter(&fs::read_to_string(format!("{RUST}/lib.rs"))?)
        .map(|capture| (capture[1].to_owned(), capture[2].to_owned()))
        .collect::<BTreeSet<_>>();
    ensure!(
        defined == &registered,
        "registered Rust command mismatch: {:?}",
        defined
            .symmetric_difference(&registered)
            .collect::<Vec<_>>()
    );
    let commands = registered
        .into_iter()
        .map(|(_, name)| name)
        .collect::<BTreeSet<_>>();
    let permissions: toml::Value =
        toml::from_str(&fs::read_to_string("src-tauri/permissions/app.toml")?)?;
    let mut allowed = BTreeSet::new();
    for item in permissions["permission"]
        .as_array()
        .context("missing IPC permissions")?
    {
        if let Some(items) = item
            .get("commands")
            .and_then(|entry| entry.get("allow"))
            .and_then(toml::Value::as_array)
        {
            for value in items {
                allowed.insert(value.as_str().context("invalid permission")?.to_owned());
            }
        }
    }
    ensure!(
        allowed == commands,
        "IPC allowlist mismatch: {:?}",
        allowed.symmetric_difference(&commands).collect::<Vec<_>>()
    );
    let calls = Regex::new(r#"\binvoke\(\s*["']([a-z0-9_]+)["']"#)?;
    let mut frontend = BTreeSet::new();
    for path in crate::files_under(Path::new("src"))? {
        if !matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("ts" | "tsx")
        ) {
            continue;
        }
        let content = fs::read_to_string(&path)?;
        for call in calls.captures_iter(&content) {
            ensure!(
                path.parent() == Some(Path::new("src/services")),
                "direct component IPC in {}",
                path.display()
            );
            frontend.insert(call[1].to_owned());
        }
    }
    ensure!(
        frontend == commands,
        "frontend IPC mismatch: {:?}",
        frontend.symmetric_difference(&commands).collect::<Vec<_>>()
    );
    Ok(())
}
