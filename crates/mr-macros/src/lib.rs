//! The attribute on a node's functions: `#[mr_macros::functions]` on the `impl` block holding
//! them, `#[function(gives = Out::ROLE)]` on each. It reads a function's form from its signature
//! and writes beside it, untouched, what follows from that alone:
//!
//! - **The form.** `&self` giving an `impl Fn`, or a value of its output's edge type's trait
//!   where that has functions called over its edges: a closure, asked once and called at will,
//!   which writes nothing. Any other function is called one at a time and gives its output's
//!   finished value; with `&mut self` it may write its node instance, and may then give no output
//!   (`#[function]`), with `&self` it writes nothing.
//! - **The state.** What `&mut self` writes goes on from what it finds there, so it runs every
//!   run; one making it anew from its inputs says so (`afresh`), and is not run again while they
//!   stand. State that only chooses among samplings held equally good says that
//!   (`chooses = Samplings {..}`).
//! - **The output.** `gives = Out::ROLE`, or `truth_of = Out::ROLE`: the truth that output
//!   approximates (`mr_core::Port::truth_of`), on the output `mr_parts::truth::Out::truth`.
//! - **The inputs.** A parameter is the input of the role it is named as (`colour` is
//!   `In::colour`; a name that is no role fails in rustc at the parameter). `impl Trait` asks the
//!   input through its edge type's functions, whatever is given and however long it is held;
//!   `&T` takes its finished value; `Option` of either is an input that need not be there (one that
//!   is only with a feature: not there without it). `impl IntoIterator<Item = impl Trait>` asks
//!   each member of a list, in their order. `extent: [u32; 2]`
//!   is the extent of what the function gives, `choices` the choices its inputs' offers make,
//!   `held: O` the parts what it gives holds, a set (`mr_core::Members`), as its readers read
//!   them (its node instance says which: `mr_core::HoldsParts`),
//!   `timer: &Timer` what a function called one at a time asks for calls by (`mr_core::Timer`).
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
}

/// One function as read from its signature.
struct Function {
    name: syn::Ident,
    /// Whether what it returns is an `impl Fn`.
    closure: bool,
    /// Whether it may write its node instance (`&mut self`).
    writes: bool,
    /// Whether others are built together with it (`pub`).
    code: bool,
    /// Whether it has a body: else it has code in other APIs alone.
    native: bool,
    said: Said,
    params: Vec<Param>,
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
    /// The output it gives, or whose truth it gives where `truth`.
    gives: Option<syn::Path>,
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
            if said.gives.is_some() {
                return Err(meta.error("a function gives one output"));
            }
            let gives = meta.value()?.parse::<syn::Path>()?;
            if gives.segments.len() < 2 {
                return Err(Error::new(gives.span(), "the output by its role: `Out::ROLE`"));
            }
            (said.gives, said.truth) = (Some(gives), truth);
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

/// Whether `f` returns an `impl Fn`.
fn gives_closure(f: &ImplItemFn) -> bool {
    let syn::ReturnType::Type(_, ty) = &f.sig.output else { return false };
    let Type::ImplTrait(of) = bare(ty) else { return false };
    of.bounds.iter().any(|b| matches!(b, syn::TypeParamBound::Trait(t) if t.path.segments.last().is_some_and(|s| s.ident == "Fn")))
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

/// Whether `of` is an `impl IntoIterator<..>`.
fn iterates(of: &syn::TypeImplTrait) -> bool {
    of.bounds.iter().any(|b| matches!(b, syn::TypeParamBound::Trait(t) if t.path.segments.last().is_some_and(|s| s.ident == "IntoIterator")))
}

/// How a parameter of type `ty` takes its input, `generics` the function's own type parameters.
fn takes(ty: &Type, generics: &[syn::Ident]) -> Result<Takes, Error> {
    match bare(ty) {
        Type::ImplTrait(of) if iterates(of) => Ok(Takes::Each),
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
    let closure = gives_closure(f);
    let refused = match (writes, closure, &said) {
        (true, true, _) => Some("a function giving a closure writes nothing: `&self`"),
        (false, _, Said { gives: None, .. }) => Some("which output it gives: `#[function(gives = Out::ROLE)]`; only one writing its node instance (`&mut self`) may give none"),
        (false, _, Said { afresh: true, .. } | Said { chooses: Some(_), .. }) => Some("`afresh` and `chooses` speak of the state it writes: `&mut self`"),
        _ => None,
    };
    if let Some(why) = refused {
        return Err(Error::new(attr.span(), why));
    }
    let mut params = vec![];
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
            if said.gives.is_none() {
                return Err(Error::new(name.span(), "the parts what it gives holds, of a function giving nothing"));
            }
            Param::Held
        } else if name == "timer" {
            if !writes {
                return Err(Error::new(name.span(), "what writes nothing asks for no call: `&mut self` takes a timer"));
            }
            Param::Timer
        } else {
            let (ty, optional) = optional(&arg.ty).map_or((&*arg.ty, false), |inner| (inner, true));
            let takes = takes(ty, &generics)?;
            if optional && matches!(takes, Takes::Each) {
                return Err(Error::new(arg.ty.span(), "a list may have no members: `impl IntoIterator<..>` without an `Option`"));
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
    let code = matches!(f.vis, syn::Visibility::Public(_));
    Ok(Some(Function { name: f.sig.ident.clone(), closure, writes, code, native: true, said, params }))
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

/// The entry of `forms()` for `f`.
fn form(f: &Function) -> Tokens {
    let name = syn::ext::IdentExt::unraw(&f.name).to_string();
    let called = if f.closure { quote!(Closure) } else { quote!(Plain) };
    let takes = f.params.iter().filter_map(|p| match p {
        Param::Input { role, takes, .. } => {
            let asked = if matches!(takes, Takes::Value(_)) { quote!(Value) } else { quote!(Functions) };
            Some(quote_spanned!(role.span()=> (::mr_core::Role::name(In::#role), ::mr_core::Asked::#asked)))
        }
        _ => None,
    });
    let extent = f.params.iter().any(|p| matches!(p, Param::Extent));
    let choices = f.params.iter().any(|p| matches!(p, Param::Choices));
    let held = f.holds();
    let timer = f.params.iter().any(|p| matches!(p, Param::Timer));
    let gives = match (&f.said.gives, f.said.truth) {
        (None, _) => quote!(None),
        (Some(_), true) => quote!(Some(::mr_core::Role::name(::mr_parts::truth::Out::truth))),
        (Some(gives), false) => quote!(Some(::mr_core::Role::name(#gives))),
    };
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
    for (k, p) in f.params.iter().enumerate() {
        let local = syn::Ident::new(&format!("taken_{k}"), Span::mixed_site());
        match p {
            Param::Extent => args.push(quote!(io.extent)),
            Param::Choices => args.push(quote!(::mr_core::Chooses::choices(&*self))),
            Param::Held => args.push(quote!(held)),
            Param::Timer => args.push(quote!(io.timer())),
            Param::Input { role, takes, optional } => {
                let edge = taken(role);
                let role = quote_spanned!(role.span()=> In::#role);
                let (get, arg) = match (takes, optional) {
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
    let Some(gives) = &f.said.gives else {
        return quote! {{
            #(#lets)*
            Self::#name(self, #(#args),*);
        }};
    };
    let edge = given(gives);
    let port = if f.said.truth { quote!(::mr_parts::truth::Out::truth) } else { quote!(#gives) };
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
