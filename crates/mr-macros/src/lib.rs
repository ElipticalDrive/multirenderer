//! The attribute on a node's functions: `#[mr_macros::functions]` on the `impl` block holding
//! them, `#[function(gives = Out::ROLE)]` on each. It reads a function's form from its signature
//! and writes beside it, untouched, what follows from that alone:
//!
//! - **The form.** `&self` giving an `impl Fn`, or a value of its output's edge type's trait
//!   where that has functions called over its edges: a closure, asked once and called at will,
//!   which writes nothing. Any other function is called one at a time and gives its output's
//!   finished value; with `&mut self` it may write its node instance, and may then give no output
//!   (`#[function]`), with `&self` it writes nothing.
//! - **The items of a set.** A closure of an item's index, `impl Fn(usize, ..) -> ..`, runs over
//!   the set the one parameter `impl Items<T>` asks (`mr_parts::formed::Items`), called once for
//!   each item of it. After the index it is handed a sink for each output it does not return, `&mut
//!   Nearest<E>`, `&mut Unique<E>` or `&mut Combined<E>` over that output's grid
//!   (`mr_core::Port::sized`; the name says how what lands on one cell comes together), or `&mut
//!   Emitted<T>` for a set. What it returns, if anything, is one value per item.
//! - **The state.** What `&mut self` writes goes on from what it finds there, so it runs every
//!   run; one making it anew from its inputs says so (`afresh`), and is not run again while they
//!   stand. So says one with `&self` that reads nothing of what another function writes there. State that only chooses among samplings held equally good says that
//!   (`chooses = Samplings {..}`).
//! - **The output.** `gives = Out::ROLE`, of several `gives = (Out::ROLE, ..)`: the one returned
//!   first, then those of its sinks, in their order; or `truth_of = Out::ROLE`: the truth that output
//!   approximates (`mr_core::Port::truth_of`), on the output `mr_parts::truth::Out::truth`.
//! - **The inputs.** A parameter is the input of the role it is named as (`colour` is
//!   `In::colour`; a name that is no role fails in rustc at the parameter). `impl Trait` asks the
//!   input through its edge type's functions, whatever is given and however long it is held;
//!   `&T` takes its finished value; `Option` of either is an input that need not be there (one that
//!   is only with a feature: not there without it). `impl IntoIterator<Item = impl Trait>` asks
//!   each member of a list, in their order. `extent: [u32; 2]`
//!   is the extent of what the function gives (of several the first that is a grid), `choices` the
//!   choices its inputs' offers make,
//!   `held: O` the parts what it gives holds, a set (`mr_core::Members`), as its readers read
//!   them, of several outputs those of the one whose type names `O` (its node instance says which: `mr_core::HoldsParts`),
//!   `timer: &Timer` what a function called one at a time asks for calls by (`mr_core::Timer`);
//!   `anew: &Anew` whether readers of the changes it gives begin over (`mr_core::Anew`).
//! - **The code.** A function that is `pub` is code others are built together with; one that is
//!   not runs by its node instance alone. A signature alone, `;` in place of a body, is a function
//!   with code in other APIs alone: rustc checks its types, and nothing calls it natively.
//! - **What a node's state is to the system** (`words`, `take_words` and the like) stands beside
//!   the functions, each method marked `#[state]`: they are `mr_core::DynInstance`'s own.
//! - **What it writes:** `forms()`, the list the node's declaration is made from
//!   (`mr_core::Node::formed`); `node(API, ..)`, that declaration with the functions and their
//!   code in the native API named; and the stand-alone form, `mr_core::DynInstance::call`, which takes each
//!   parameter from its role as its edge type says (`mr_parts::formed`) and calls the one function
//!   the author wrote: a closure run over every cell into a buffer, a finished buffer read by a
//!   closure.
//!
//! The crate's other macro, [`Wire`](macro@Wire), is a derive ([`wire`]).
//!
//! What cannot be read is refused at the author's own token; the item is passed through beside
//! the error, so the function stays known to the editor while it is typed.
mod wire;

use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as Tokens};
use quote::{ToTokens, quote, quote_spanned};
use syn::spanned::Spanned;
use syn::{Error, FnArg, GenericArgument, GenericParam, ImplItem, ImplItemFn, ItemImpl, Pat, PathArguments, Type};

/// How a parameter takes its input.
enum Takes {
    /// Asked through its edge type's functions (`impl Trait`, or a generic of the function).
    Asked,
    /// Each member of a list asked so (`impl IntoIterator<Item = ..>`).
    Each,
    /// Its finished value, of this type (`&T`).
    Value(Box<Type>),
    /// The set it runs over, by the item (`impl Items<T>`).
    Items,
}

/// What a closure of an item is handed for one output it does not return: a sink of this name, one
/// of [`SINKS`], over elements of this type.
struct Sink {
    name: syn::Ident,
    of: Type,
}

/// The sinks of `mr_core`, each with what the form says of it.
const SINKS: [(&str, &str); 4] = [
    ("Nearest", "Lands(::mr_core::Combine::Nearest)"),
    ("Unique", "Lands(::mr_core::Combine::Unique)"),
    ("Combined", "Lands(::mr_core::Combine::Stated)"),
    ("Emitted", "Emits"),
];

/// What a closure of an item is handed and returns.
struct PerItem {
    sinks: Vec<Sink>,
    /// The type it returns, if any.
    returns: Option<Type>,
}

/// One parameter after the receiver.
enum Param {
    /// The input of the role named, which need not be there where `optional`.
    Input { role: syn::Ident, takes: Takes, optional: bool },
    /// The extent of what the function gives.
    Extent,
    /// The choices its inputs' offers make.
    Choices,
    /// The parts what the function gives holds.
    Held,
    /// The timer its node instance asks for calls by.
    Timer,
    /// Whether it is called for readers that begin over.
    Anew,
}

/// One function as read from its signature.
struct Function {
    name: syn::Ident,
    /// Whether what it returns is an `impl Fn`.
    closure: bool,
    /// Of a closure of an item.
    item: Option<PerItem>,
    /// Whether it may write its node instance (`&mut self`).
    writes: bool,
    /// Whether others are built together with it (`pub`).
    code: bool,
    /// Whether it has a body: else it has code in other APIs alone.
    native: bool,
    said: Said,
    params: Vec<Param>,
    /// Which of the outputs it gives the parts it is told are of.
    told: usize,
}

impl Function {
    /// Whether it is told the parts what it gives holds.
    fn holds(&self) -> bool {
        self.params.iter().any(|p| matches!(p, Param::Held))
    }
}

/// What the attribute on a function says beside its signature.
#[derive(Default)]
struct Said {
    /// The outputs it gives, or the one whose truth it gives where `truth`.
    gives: Vec<syn::Path>,
    truth: bool,
    afresh: bool,
    chooses: Option<syn::Expr>,
}

/// What `attr`, `#[function(..)]`, says.
fn said(attr: &syn::Attribute) -> Result<Said, Error> {
    let mut said = Said::default();
    if matches!(attr.meta, syn::Meta::Path(_)) {
        return Ok(said);
    }
    attr.parse_nested_meta(|meta| {
        let truth = meta.path.is_ident("truth_of");
        if truth || meta.path.is_ident("gives") {
            if !said.gives.is_empty() {
                return Err(meta.error("said before: several outputs are `gives = (Out::ROLE, ..)`"));
            }
            let value = meta.value()?;
            let gives: Vec<syn::Path> = if !truth && value.peek(syn::token::Paren) {
                let several;
                syn::parenthesized!(several in value);
                several.parse_terminated(syn::Path::parse_mod_style, syn::Token![,])?.into_iter().collect()
            } else {
                vec![value.parse()?]
            };
            if let Some(gives) = gives.iter().find(|g| g.segments.len() < 2) {
                return Err(Error::new(gives.span(), "the output by its role: `Out::ROLE`"));
            }
            if gives.is_empty() {
                return Err(meta.error("the outputs by their roles: `(Out::ROLE, ..)`"));
            }
            (said.gives, said.truth) = (gives, truth);
        } else if meta.path.is_ident("afresh") {
            said.afresh = true;
        } else if meta.path.is_ident("chooses") {
            said.chooses = Some(meta.value()?.parse()?);
        } else {
            return Err(meta.error(
                "a function states `gives = Out::ROLE` or `truth_of = Out::ROLE`, `afresh` and `chooses = ..`: the rest is read from its signature",
            ));
        }
        Ok(())
    })?;
    Ok(said)
}

/// The arguments and the return of the `impl Fn` that `f` returns, if it returns one.
fn gives_closure(f: &ImplItemFn) -> Option<&syn::ParenthesizedGenericArguments> {
    let syn::ReturnType::Type(_, ty) = &f.sig.output else { return None };
    let Type::ImplTrait(of) = bare(ty) else { return None };
    of.bounds.iter().find_map(|b| match b {
        syn::TypeParamBound::Trait(t) => t.path.segments.last().filter(|s| s.ident == "Fn"),
        _ => None,
    }).and_then(|s| match &s.arguments {
        PathArguments::Parenthesized(of) => Some(of),
        _ => None,
    })
}

/// What the closure `of` is handed and returns, where it is one of an item: its first argument an
/// index, `usize`.
fn per_item(of: &syn::ParenthesizedGenericArguments) -> Result<Option<PerItem>, Error> {
    let mut args = of.inputs.iter();
    if !args.next().is_some_and(|a| matches!(bare(a), Type::Path(p) if p.path.is_ident("usize"))) {
        return Ok(None);
    }
    let sinks = args.map(|arg| {
        let sink = match bare(arg) {
            Type::Reference(r) if r.mutability.is_some() => match bare(&r.elem) {
                Type::Path(p) => p.path.segments.last().and_then(|s| match &s.arguments {
                    PathArguments::AngleBracketed(of) => match of.args.first() {
                        Some(GenericArgument::Type(of)) if SINKS.iter().any(|(name, _)| s.ident == name) => {
                            Some(Sink { name: s.ident.clone(), of: of.clone() })
                        }
                        _ => None,
                    },
                    _ => None,
                }),
                _ => None,
            },
            _ => None,
        };
        sink.ok_or_else(|| Error::new(arg.span(), "after its index a closure of an item is handed sinks: `&mut Nearest<E>`, `&mut Unique<E>`, `&mut Combined<E>` or `&mut Emitted<T>`"))
    }).collect::<Result<Vec<Sink>, Error>>()?;
    let returns = match &of.output {
        syn::ReturnType::Type(_, ty) if !matches!(bare(ty), Type::Tuple(t) if t.elems.is_empty()) => Some((**ty).clone()),
        _ => None,
    };
    Ok(Some(PerItem { sinks, returns }))
}

/// Whether the tokens of `of` name `what`.
fn names(of: Tokens, what: &syn::Ident) -> bool {
    of.into_iter().any(|t| match t {
        proc_macro2::TokenTree::Ident(i) => i == *what,
        proc_macro2::TokenTree::Group(g) => names(g.stream(), what),
        _ => false,
    })
}

/// `Option<T>`'s `T`, where `ty` is one.
fn optional(ty: &Type) -> Option<&Type> {
    let Type::Path(p) = ty else { return None };
    let last = p.path.segments.last()?;
    let PathArguments::AngleBracketed(args) = &last.arguments else { return None };
    match (last.ident == "Option", args.args.first()) {
        (true, Some(GenericArgument::Type(inner))) if args.args.len() == 1 => Some(inner),
        _ => None,
    }
}

/// `ty` without the brackets around it.
fn bare(ty: &Type) -> &Type {
    match ty {
        Type::Paren(p) => bare(&p.elem),
        Type::Group(g) => bare(&g.elem),
        _ => ty,
    }
}

/// Whether `of` is an `impl NAME<..>`.
fn is_impl(of: &syn::TypeImplTrait, name: &str) -> bool {
    of.bounds.iter().any(|b| matches!(b, syn::TypeParamBound::Trait(t) if t.path.segments.last().is_some_and(|s| s.ident == name)))
}

/// How a parameter of type `ty` takes its input, `generics` the function's own type parameters.
fn takes(ty: &Type, generics: &[syn::Ident]) -> Result<Takes, Error> {
    match bare(ty) {
        Type::ImplTrait(of) if is_impl(of, "IntoIterator") => Ok(Takes::Each),
        Type::ImplTrait(of) if is_impl(of, "Items") => Ok(Takes::Items),
        Type::ImplTrait(_) => Ok(Takes::Asked),
        Type::Path(p) if p.path.get_ident().is_some_and(|i| generics.contains(i)) => Ok(Takes::Asked),
        Type::Reference(r) if r.mutability.is_none() => match bare(&r.elem) {
            Type::ImplTrait(_) => Err(Error::new(ty.span(), "an input that is asked is taken by value, `impl Trait`: what is given may be a reference to one")),
            Type::Slice(_) => Err(Error::new(ty.span(), "the members of a list are asked: `impl IntoIterator<Item = impl Trait>`")),
            inner => Ok(Takes::Value(Box::new(inner.clone()))),
        },
        _ => Err(Error::new(
            ty.span(),
            "a parameter is an input by its role's name: `&T` takes its finished value, `impl Trait` asks it through its edge type's functions, `Option` of either need not be there",
        )),
    }
}

/// The function `f` as its signature says, its attribute `#[function(..)]` taken off; none where
/// it has no such attribute.
fn read(f: &mut ImplItemFn) -> Result<Option<Function>, Error> {
    let Some(at) = f.attrs.iter().position(|a| a.path().is_ident("function")) else { return Ok(None) };
    let attr = f.attrs.remove(at);
    let said = said(&attr)?;
    let generics: Vec<syn::Ident> = f.sig.generics.params.iter().filter_map(|p| match p {
        GenericParam::Type(t) => Some(t.ident.clone()),
        _ => None,
    }).collect();
    let mut args = f.sig.inputs.iter();
    let writes = match args.next() {
        Some(FnArg::Receiver(r)) if r.reference.is_some() && r.colon_token.is_none() => r.mutability.is_some(),
        other => {
            let span = other.map_or(f.sig.paren_token.span.join(), Spanned::span);
            return Err(Error::new(span, "`&self`: it writes nothing; `&mut self`: it may write its node instance"));
        }
    };
    let fn_given = gives_closure(f);
    let closure = fn_given.is_some();
    let item = fn_given.map(per_item).transpose()?.flatten();
    let refused = match (writes, closure, &said) {
        (true, true, _) => Some("a function giving a closure writes nothing: `&self`"),
        (false, _, Said { gives, .. }) if gives.is_empty() => Some("which output it gives: `#[function(gives = Out::ROLE)]`; only one writing its node instance (`&mut self`) may give none"),
        (false, _, Said { chooses: Some(_), .. }) => Some("`chooses` speaks of the state it writes: `&mut self`"),
        _ => None,
    };
    if let Some(why) = refused {
        return Err(Error::new(attr.span(), why));
    }
    // One output for what is returned, one for each sink.
    let given = item.as_ref().map_or(1, |i| i.sinks.len() + i.returns.is_some() as usize);
    if said.gives.len() > given || item.is_some() && said.gives.len() != given {
        let why = match &item {
            Some(_) => format!("its closure gives {given}, what it returns first, then each sink: as many outputs, `gives = (Out::ROLE, ..)`"),
            None => "it returns one value: one output, the others through the sinks of a closure of an item (`impl Fn(usize, ..)`)".to_string(),
        };
        return Err(Error::new(attr.span(), why));
    }
    let mut params = vec![];
    let mut told = 0;
    for arg in args {
        let FnArg::Typed(arg) = arg else { unreachable!("a receiver stands first") };
        let Pat::Ident(name) = &*arg.pat else {
            return Err(Error::new(arg.pat.span(), "a parameter is named as the role of its input"));
        };
        let name = &name.ident;
        params.push(if name == "extent" {
            Param::Extent
        } else if name == "choices" {
            Param::Choices
        } else if name == "held" {
            if said.gives.is_empty() {
                return Err(Error::new(name.span(), "the parts what it gives holds, of a function giving nothing"));
            }
            if let (Some(item), 2..) = (&item, said.gives.len()) {
                let of = match bare(&arg.ty) {
                    Type::Path(p) => p.path.get_ident(),
                    _ => None,
                };
                let types = item.returns.iter().chain(item.sinks.iter().map(|s| &s.of));
                let held: Vec<usize> = types.enumerate().filter(|(_, ty)| of.is_some_and(|of| names(ty.to_token_stream(), of))).map(|(k, _)| k).collect();
                let [one] = held[..] else {
                    return Err(Error::new(arg.ty.span(), "the parts of one output's elements: a type parameter that the type of that output alone names"));
                };
                told = one;
            }
            Param::Held
        } else if name == "timer" {
            if !writes {
                return Err(Error::new(name.span(), "what writes nothing asks for no call: `&mut self` takes a timer"));
            }
            Param::Timer
        } else if name == "anew" {
            if !writes {
                return Err(Error::new(name.span(), "what keeps nothing gives all again as it is: `&mut self` takes this"));
            }
            Param::Anew
        } else {
            let (ty, optional) = optional(&arg.ty).map_or((&*arg.ty, false), |inner| (inner, true));
            let takes = takes(ty, &generics)?;
            if optional && matches!(takes, Takes::Each) {
                return Err(Error::new(arg.ty.span(), "a list may have no members: `impl IntoIterator<..>` without an `Option`"));
            }
            if matches!(takes, Takes::Items) && (optional || item.is_none()) {
                return Err(Error::new(arg.ty.span(), "the set a function runs over: it is there, and the function gives a closure of an item, `impl Fn(usize, ..)`"));
            }
            Param::Input { role: name.clone(), takes, optional }
        });
    }
    // Code built together hands them in this order.
    let first = |p: &Param| match p {
        Param::Choices => 0,
        Param::Held => 1,
        Param::Extent => 2,
        _ => 3,
    };
    if !params.is_sorted_by_key(first) {
        return Err(Error::new(f.sig.paren_token.span.join(), "`choices` first, then `held`, then `extent`, then the inputs"));
    }
    let sets = params.iter().filter(|p| matches!(p, Param::Input { takes: Takes::Items, .. })).count();
    if item.is_some() && sets != 1 {
        return Err(Error::new(f.sig.output.span(), "a closure of an item runs over one set: one parameter `impl Items<T>`"));
    }
    let code = matches!(f.vis, syn::Visibility::Public(_));
    Ok(Some(Function { name: f.sig.ident.clone(), closure, item, writes, code, native: true, said, params, told }))
}

/// The function a signature without a body states, and that signature, for rustc to check its types
/// (as a trait's); none where the item `of` of the block is no such signature.
fn stated(of: &Tokens) -> Result<Option<(Function, syn::TraitItemFn)>, Error> {
    use syn::parse::Parser;
    let parsed = |input: syn::parse::ParseStream| Ok((input.call(syn::Attribute::parse_outer)?, input.parse::<syn::Visibility>()?, input.parse::<syn::TraitItemFn>()?));
    let Ok((attrs, vis, mut f)) = parsed.parse2(of.clone()) else { return Ok(None) };
    if !attrs.iter().any(|a| a.path().is_ident("function")) {
        return Ok(None);
    }
    if let syn::Visibility::Public(at) = vis {
        return Err(Error::new(at.span(), "a signature without a body has no code others are built together with: not `pub`"));
    }
    let sig = f.sig.clone();
    let mut whole = ImplItemFn { attrs, vis, defaultness: None, sig, block: syn::parse_quote!({}) };
    let read = read(&mut whole)?;
    f.attrs = whole.attrs;
    Ok(read.map(|read| (Function { native: false, ..read }, f)))
}

/// The edge type of the input of role `role`, as its node type states it.
fn taken(role: &syn::Ident) -> Tokens {
    quote_spanned!(role.span()=> <In as ::mr_core::TakesEdge<{ In::#role as usize }>>::Edge)
}

/// The edge type of the output `gives` (`Out::ROLE`), as its node type states it.
fn given(gives: &syn::Path) -> Tokens {
    let mut of = gives.clone();
    of.segments.pop();
    let of = of.segments.into_iter().map(|s| s.into_token_stream());
    let of = quote!(#(#of)::*);
    quote_spanned!(gives.span()=> <#of as ::mr_core::GivesEdge<{ #gives as usize }>>::Edge)
}

/// The output `f` writes where it says it gives `gives`.
fn output(f: &Function, gives: &syn::Path) -> Tokens {
    if f.said.truth { quote!(::mr_parts::truth::Out::truth) } else { quote!(#gives) }
}

/// The entry of `forms()` for `f`.
fn form(f: &Function) -> Tokens {
    let name = syn::ext::IdentExt::unraw(&f.name).to_string();
    let called = if f.closure { quote!(Closure) } else { quote!(Plain) };
    let takes = f.params.iter().filter_map(|p| match p {
        Param::Input { role, takes, .. } => {
            let asked = match takes {
                Takes::Value(_) => quote!(Value),
                Takes::Items => quote!(Items),
                Takes::Asked | Takes::Each => quote!(Functions),
            };
            Some(quote_spanned!(role.span()=> (::mr_core::Role::name(In::#role), ::mr_core::Asked::#asked)))
        }
        _ => None,
    });
    let extent = f.params.iter().any(|p| matches!(p, Param::Extent));
    let choices = f.params.iter().any(|p| matches!(p, Param::Choices));
    let timer = f.params.iter().any(|p| matches!(p, Param::Timer));
    let anew = f.params.iter().any(|p| matches!(p, Param::Anew));
    let roles: Vec<Tokens> = f.said.gives.iter().map(|gives| {
        let port = output(f, gives);
        quote!(::mr_core::Role::name(#port))
    }).collect();
    let held = match f.holds() {
        true => {
            let of = &roles[f.told];
            quote!(Some(#of))
        }
        false => quote!(None),
    };
    // What it returns has no sink; each other output has the one its closure is handed.
    let sinks: Vec<Tokens> = f.item.iter().flat_map(|i| &i.sinks).map(|sink| {
        let says = SINKS.iter().find(|(name, _)| sink.name == name).expect("read as one of them").1;
        let says: Tokens = says.parse().expect("tokens");
        quote!(Some(::mr_core::Sink::#says))
    }).collect();
    let returned = roles.len() - sinks.len();
    let sinks = std::iter::repeat_n(quote!(None), returned).chain(sinks);
    let gives = quote!(vec![#((#roles, #sinks)),*]);
    let (writes, afresh, native) = (f.writes, f.said.afresh, f.native);
    let chooses = f.said.chooses.as_ref().map_or(quote!(None), |c| quote!(Some(#c)));
    quote! {
        ::mr_core::Signature {
            name: #name,
            called: ::mr_core::Called::#called,
            takes: vec![#(#takes),*],
            gives: #gives,
            writes: #writes,
            afresh: #afresh,
            chooses: #chooses,
            extent: #extent,
            choices: #choices,
            held: #held,
            native: #native,
            timer: #timer,
            anew: #anew,
        }
    }
}

/// The arm of the stand-alone form calling `f`: each parameter taken from its role, the one
/// function called, what it gives written.
fn arm(f: &Function) -> Tokens {
    if !f.native {
        let why = format!("`{}` has code in other APIs alone", f.name);
        return quote!(unreachable!(#why));
    }
    let (mut lets, mut args) = (vec![], vec![]);
    let mut set = None;
    for (k, p) in f.params.iter().enumerate() {
        let local = syn::Ident::new(&format!("taken_{k}"), Span::mixed_site());
        match p {
            Param::Extent => args.push(quote!(io.extent)),
            Param::Choices => args.push(quote!(::mr_core::Chooses::choices(&*self))),
            Param::Held => args.push(quote!(held)),
            Param::Timer => args.push(quote!(io.timer())),
            Param::Anew => args.push(quote!(io.anew())),
            Param::Input { role, takes, optional } => {
                let edge = taken(role);
                let role = quote_spanned!(role.span()=> In::#role);
                if let Takes::Items = takes {
                    set = Some(local.clone());
                }
                let (get, arg) = match (takes, optional) {
                    (Takes::Items, _) => (quote!(::mr_parts::formed::taken::<#edge>(io, #role)), quote!(#local)),
                    (Takes::Asked, false) => (quote!(::mr_parts::formed::taken::<#edge>(io, #role)), quote!(#local)),
                    (Takes::Asked, true) => (quote!(::mr_parts::formed::taken_if::<#edge>(io, #role)), quote!(#local)),
                    (Takes::Each, _) => (quote!(::mr_parts::formed::members::<#edge>(io, #role)), quote!(#local)),
                    (Takes::Value(ty), false) => (quote!(io.read::<#ty>(#role)), quote!(#local)),
                    (Takes::Value(ty), true) => (quote!(io.read_if::<#ty>(#role)), quote!(#local)),
                };
                lets.push(quote!(let #local = #get;));
                args.push(arg);
            }
        }
    }
    let name = &f.name;
    if let (Some(item), Some(set)) = (&f.item, set) {
        return per_item_arm(f, item, &set, &lets, &args);
    }
    let Some(gives) = f.said.gives.first() else {
        return quote! {{
            #(#lets)*
            Self::#name(self, #(#args),*);
        }};
    };
    let edge = given(gives);
    let port = output(f, gives);
    // What it gives, beside the parts that holds where it is told them.
    let (held, given) = match f.holds() {
        true => (Some(quote!(let held = <#edge as ::mr_parts::formed::OfParts>::held(::mr_core::HoldsParts::held(&*self));)), quote!((held, Self::#name(self, #(#args),*)))),
        false => (None, quote!(Self::#name(self, #(#args),*))),
    };
    quote! {{
        let made: #edge = {
            #held
            #(#lets)*
            <#edge as ::mr_parts::formed::Given<_, _>>::made(io, #given)
        };
        io.write::<#edge>(#port, made);
    }}
}

/// The arm calling `f`, which gives a closure of an item: its inputs taken by `lets` and handed as
/// `args`, the set it runs over in the local `set`; a sink for each output, made and taken as the
/// output's edge type says, the closure called for each item the call is given.
fn per_item_arm(f: &Function, item: &PerItem, set: &syn::Ident, lets: &[Tokens], args: &[Tokens]) -> Tokens {
    let name = &f.name;
    let gives = &f.said.gives;
    let returned = item.returns.is_some();
    let kinds: Vec<syn::Ident> = returned.then(|| syn::Ident::new("Emitted", Span::call_site())).into_iter()
        .chain(item.sinks.iter().map(|s| s.name.clone())).collect();
    let locals: Vec<syn::Ident> = (0..kinds.len()).map(|k| syn::Ident::new(&format!("sink_{k}"), Span::mixed_site())).collect();
    let edges: Vec<Tokens> = gives.iter().map(given).collect();
    // The parts its elements hold: of the output it is told them of.
    let bits: Vec<Tokens> = (0..kinds.len()).map(|k| if f.holds() && k == f.told { quote!(bits) } else { quote!(0) }).collect();
    let extents = kinds.iter().zip(gives).map(|(kind, role)| if kind == "Emitted" { quote!([0, 0]) } else { quote!(io.grid(#role)) });
    let nearest: Vec<&syn::Ident> = kinds.iter().zip(&locals).filter(|(kind, _)| *kind == "Nearest").map(|(_, local)| local).collect();
    let handed = &locals[returned as usize..];
    let call = quote!(each(i as usize, #(&mut #handed),*));
    let call = match returned {
        true => {
            let into = &locals[0];
            quote!({
                let value = #call;
                #into.put(value);
            })
        }
        false => call,
    };
    let told = f.holds().then(|| {
        let edge = &edges[f.told];
        quote! {
            let bits = ::mr_core::HoldsParts::held(&*self);
            let held = <#edge as ::mr_parts::formed::OfParts>::held(bits);
        }
    });
    let writes = kinds.iter().zip(&locals).zip(gives).zip(edges.iter().zip(&bits)).map(|(((kind, local), role), (edge, bits))| {
        let keys = (kind == "Nearest").then(|| quote!(io.write_keys(#role, &#local);));
        quote! {
            #keys
            io.write::<#edge>(#role, <#edge as ::mr_parts::formed::Lands<_>>::landed(#local, #bits));
        }
    });
    quote! {{
        #told
        #(let mut #locals: ::mr_core::#kinds<_> = <#edges as ::mr_parts::formed::Lands<_>>::sink(#extents, #bits);)*
        {
            #(#lets)*
            let given = ::mr_parts::formed::Items::given(&#set);
            let each = Self::#name(self, #(#args),*);
            for i in given.runs().iter().cloned().flatten() {
                #(#nearest.of_item(i);)*
                #call;
            }
        }
        #(#writes)*
    }}
}

/// What stands beside the `impl` block `item`: its forms, its declaration and its stand-alone form.
fn written(args: Tokens, item: &mut ItemImpl) -> Result<Tokens, Error> {
    if !args.is_empty() {
        return Err(Error::new(args.span(), "it takes nothing: each function says what its signature does not"));
    }
    if let Some((_, of, _)) = &item.trait_ {
        return Err(Error::new(of.span(), "the functions of a node stand in an `impl` block of its own"));
    }
    let (state, own): (Vec<ImplItem>, _) = std::mem::take(&mut item.items).into_iter().partition(|i| matches!(i, ImplItem::Fn(f) if of_state(f)));
    item.items = own;
    let state: Vec<ImplItem> = state.into_iter().map(|mut i| {
        if let ImplItem::Fn(f) = &mut i {
            f.attrs.retain(|a| !a.path().is_ident("state"));
        }
        i
    }).collect();
    let mut functions = vec![];
    let mut signatures = vec![];
    let mut errors: Option<Error> = None;
    let mut wrong = |e: Error| match &mut errors {
        Some(all) => all.combine(e),
        None => errors = Some(e),
    };
    item.items.retain_mut(|i| {
        let read = match i {
            ImplItem::Fn(f) => read(f),
            ImplItem::Verbatim(of) => stated(of).map(|s| s.map(|(f, signature)| {
                signatures.push(signature);
                f
            })),
            _ => return true,
        };
        // A signature without a body is no item rustc takes in such a block.
        let keeps = matches!(i, ImplItem::Fn(_)) || matches!(read, Ok(None));
        match read {
            Ok(f) => functions.extend(f),
            Err(e) => wrong(e),
        }
        keeps
    });
    if let Some(e) = errors {
        return Err(e);
    }
    if functions.is_empty() {
        return Err(Error::new(item.self_ty.span(), "no function of it is marked `#[function(gives = Out::ROLE)]`"));
    }
    let (generics, ty, bounds) = (&item.generics, &item.self_ty, &item.generics.where_clause);
    let (of, _, _) = generics.split_for_impl();
    let forms = functions.iter().map(form);
    // The native code of a type that is one: its functions by their paths. One generic over
    // something names its code itself, per thing.
    let node = generics.params.is_empty().then(|| {
        let names: Vec<String> = functions.iter().filter(|f| f.code).map(|f| format!("{}::{}", ty.to_token_stream().to_string().replace(' ', ""), f.name)).collect();
        let code = match names.is_empty() {
            true => quote!(::core::option::Option::None),
            false => {
                let names = names.join(", ");
                quote!(::core::option::Option::Some(concat!(module_path!(), "::{", #names, "}")))
            }
        };
        quote! {
            /// The declaration `node` with its functions, as their signatures say, and their
            /// code in the native API `api`: these same functions, those that are `pub`.
            pub fn node(api: &'static str, node: ::mr_core::Node) -> ::mr_core::Node {
                node.formed(Self::forms(), api, #code)
            }
        }
    });
    let arms = functions.iter().enumerate().map(|(k, f)| {
        let arm = arm(f);
        quote!(#k => #arm,)
    });
    let signatures = (!signatures.is_empty()).then(|| quote! {
        const _: () = {
            /// The signatures without a body, their types as rustc knows them.
            #[allow(dead_code)]
            trait Stated {
                #(#signatures)*
            }
        };
    });
    Ok(quote! {
        impl #of #ty #bounds {
            /// The form of each of its functions, read from its signature.
            pub fn forms() -> ::std::vec::Vec<::mr_core::Signature> {
                vec![#(#forms),*]
            }
            #node
        }
        impl #of ::mr_core::DynInstance for #ty #bounds {
            fn call(&mut self, function: usize, io: &mut ::mr_core::Io) {
                match function {
                    #(#arms)*
                    _ => unreachable!("it has no further function"),
                }
            }
            #(#state)*
        }
        #signatures
    })
}

/// Whether `f` is a method of `mr_core::DynInstance` saying what the node's state is.
fn of_state(f: &ImplItemFn) -> bool {
    f.attrs.iter().any(|a| a.path().is_ident("state"))
}

/// See the crate's own text.
#[proc_macro_attribute]
pub fn functions(args: TokenStream, item: TokenStream) -> TokenStream {
    let mut item = syn::parse_macro_input!(item as ItemImpl);
    let beside = written(args.into(), &mut item).unwrap_or_else(|e| {
        // The attributes of the functions go even so: rustc knows none of them.
        for i in &mut item.items {
            if let ImplItem::Fn(f) = i {
                f.attrs.retain(|a| !a.path().is_ident("function") && !a.path().is_ident("state"));
            }
        }
        e.to_compile_error()
    });
    quote!(#item #beside).into()
}

/// How a value goes over a connection, from its declaration: see `wire.rs`.
#[proc_macro_derive(Wire)]
pub fn wire(item: TokenStream) -> TokenStream {
    let item = syn::parse_macro_input!(item as syn::Item);
    wire::derived(&item).unwrap_or_else(|e| e.to_compile_error()).into()
}
