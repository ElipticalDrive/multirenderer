//! The attribute on a node's functions: `#[mr_macros::functions]` on the `impl` block holding
//! them, `#[function(gives = Out::ROLE)]` on each. It reads a function's form from its signature
//! and writes beside it, untouched, what follows from that alone:
//!
//! - **The form.** `&self`: the function gives a closure (an `impl Fn`, or a value of its
//!   output's edge type's trait where that has several functions), asked once and called at will,
//!   which writes nothing. `&mut self`: it is called one at a time, may write its node instance
//!   and gives its output's finished value.
//! - **The inputs.** A parameter is the input of the role it is named as (`colour` is
//!   `In::colour`; a name that is no role fails in rustc at the parameter). `impl Trait`, by
//!   reference or by value, asks the input through its edge type's functions; `&T` takes its
//!   finished value; `Option` of either is an input that need not be there. `extent: [u32; 2]`
//!   is the extent of what the function gives, `choices` the choices its inputs' offers make,
//!   `timer: &Timer` what a function called one at a time asks for calls by (`mr_core::Timer`).
//!   `#[features]` marks the set of features the node is made with, `#[group]` a value made of
//!   several inputs, which its type names (`mr_core::Grouped`).
//! - **What it writes:** `forms()`, the list the node's declaration is made from
//!   (`mr_core::Node::formed`); `node(API, ..)`, that declaration with the functions and their
//!   code in the native API named; and the stand-alone form, `mr_core::DynInstance::call`, which takes each
//!   parameter from its role as its edge type says (`mr_parts::formed`) and calls the one function
//!   the author wrote: a closure run over every cell into a buffer, a finished buffer read by a
//!   closure. `#[mr_macros::functions(call = by_hand)]` leaves that last to the author.
//!
//! What cannot be read is refused at the author's own token; the item is passed through beside
//! the error, so the function stays known to the editor while it is typed.
use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as Tokens};
use quote::{ToTokens, quote, quote_spanned};
use syn::spanned::Spanned;
use syn::{Error, FnArg, GenericArgument, GenericParam, ImplItem, ImplItemFn, ItemImpl, Pat, PathArguments, Type};

/// How a parameter takes its input.
enum Takes {
    /// Asked through its edge type's functions, the parameter a reference (`&impl Trait`).
    Asked,
    /// The same, the parameter taken by value (`impl Trait`, or a generic of the function).
    Owned,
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
    /// The timer its node instance asks for calls by.
    Timer,
    /// The set of features its node is made with.
    Features,
    /// Several inputs as one value of this type, which names them.
    Group(Box<Type>),
}

/// One function as read from its signature.
struct Function {
    name: syn::Ident,
    closure: bool,
    gives: syn::Path,
    params: Vec<Param>,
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

/// How a parameter of type `ty` takes its input, `generics` the function's own type parameters.
fn takes(ty: &Type, generics: &[syn::Ident]) -> Result<Takes, Error> {
    match bare(ty) {
        Type::ImplTrait(_) => Ok(Takes::Owned),
        Type::Path(p) if p.path.get_ident().is_some_and(|i| generics.contains(i)) => Ok(Takes::Owned),
        Type::Reference(r) if r.mutability.is_none() => match bare(&r.elem) {
            Type::ImplTrait(_) => Ok(Takes::Asked),
            Type::Slice(_) => Err(Error::new(ty.span(), "a role that is a list is taken as a slice, which this attribute does not write yet")),
            inner => Ok(Takes::Value(Box::new(inner.clone()))),
        },
        _ => Err(Error::new(
            ty.span(),
            "a parameter is an input by its role's name: `&T` takes its finished value, `impl Trait` or `&impl Trait` asks it through its edge type's functions, `Option` of either need not be there",
        )),
    }
}

/// The function `f` as its signature says, its attribute `#[function(..)]` taken off; none where
/// it has no such attribute.
fn read(f: &mut ImplItemFn) -> Result<Option<Function>, Error> {
    let Some(at) = f.attrs.iter().position(|a| a.path().is_ident("function")) else { return Ok(None) };
    let attr = f.attrs.remove(at);
    let mut gives = None;
    attr.parse_nested_meta(|meta| match meta.path.is_ident("gives") {
        true => {
            gives = Some(meta.value()?.parse::<syn::Path>()?);
            Ok(())
        }
        false => Err(meta.error("`gives = Out::ROLE` is all a function states: the rest is read from its signature")),
    })?;
    let gives = gives.ok_or_else(|| Error::new(attr.span(), "which output it gives: `#[function(gives = Out::ROLE)]`"))?;
    if gives.segments.len() < 2 {
        return Err(Error::new(gives.span(), "the output by its role: `Out::ROLE`"));
    }
    let generics: Vec<syn::Ident> = f.sig.generics.params.iter().filter_map(|p| match p {
        GenericParam::Type(t) => Some(t.ident.clone()),
        _ => None,
    }).collect();
    let mut args = f.sig.inputs.iter();
    let closure = match args.next() {
        Some(FnArg::Receiver(r)) if r.reference.is_some() && r.colon_token.is_none() => r.mutability.is_none(),
        other => {
            let span = other.map_or(f.sig.paren_token.span.join(), Spanned::span);
            return Err(Error::new(span, "`&self`: it gives a closure, called at will; `&mut self`: it is called one at a time"));
        }
    };
    let mut params = vec![];
    let mut marks = vec![];
    for arg in args {
        let FnArg::Typed(arg) = arg else { unreachable!("a receiver stands first") };
        let mark = |name: &str| arg.attrs.iter().any(|a| a.path().is_ident(name));
        marks.push((mark("features"), mark("group")));
        let Pat::Ident(name) = &*arg.pat else {
            return Err(Error::new(arg.pat.span(), "a parameter is named as the role of its input"));
        };
        let name = &name.ident;
        let (features, group) = marks.pop().expect("pushed");
        params.push(if features {
            Param::Features
        } else if group {
            Param::Group(arg.ty.clone())
        } else if name == "extent" {
            Param::Extent
        } else if name == "choices" {
            Param::Choices
        } else if name == "timer" {
            if closure {
                return Err(Error::new(name.span(), "a closure asks for no call: `&mut self` takes a timer"));
            }
            Param::Timer
        } else {
            let (ty, optional) = optional(&arg.ty).map_or((&*arg.ty, false), |inner| (inner, true));
            Param::Input { role: name.clone(), takes: takes(ty, &generics)?, optional }
        });
    }
    unmarked(f);
    Ok(Some(Function { name: f.sig.ident.clone(), closure, gives, params }))
}

/// `f` without the marks on its parameters, which rustc knows none of.
fn unmarked(f: &mut ImplItemFn) {
    for arg in &mut f.sig.inputs {
        if let FnArg::Typed(arg) = arg {
            arg.attrs.retain(|a| !a.path().is_ident("features") && !a.path().is_ident("group"));
        }
    }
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
    let name = f.name.to_string();
    let called = if f.closure { quote!(Closure) } else { quote!(Plain) };
    let takes = f.params.iter().filter_map(|p| match p {
        Param::Input { role, takes, .. } => {
            let asked = if matches!(takes, Takes::Value(_)) { quote!(Value) } else { quote!(Functions) };
            Some(quote_spanned!(role.span()=> vec![(::mr_core::Role::name(In::#role), ::mr_core::Asked::#asked)]))
        }
        Param::Group(ty) => Some(quote_spanned!(ty.span()=> <#ty as ::mr_core::Grouped>::takes())),
        _ => None,
    });
    let extent = f.params.iter().any(|p| matches!(p, Param::Extent));
    let choices = f.params.iter().any(|p| matches!(p, Param::Choices));
    let timer = f.params.iter().any(|p| matches!(p, Param::Timer));
    let gives = &f.gives;
    quote! {
        ::mr_core::Signature {
            name: #name,
            called: ::mr_core::Called::#called,
            takes: ::std::iter::empty::<(&'static str, ::mr_core::Asked)>()#(.chain(#takes))*.collect(),
            gives: ::mr_core::Role::name(#gives),
            extent: #extent,
            choices: #choices,
            timer: #timer,
        }
    }
}

/// The arm of the stand-alone form calling `f`: each parameter taken from its role, the one
/// function called, what it gives written.
fn arm(f: &Function) -> Tokens {
    let (mut lets, mut args) = (vec![], vec![]);
    for (k, p) in f.params.iter().enumerate() {
        let local = syn::Ident::new(&format!("taken_{k}"), Span::mixed_site());
        match p {
            Param::Extent => args.push(quote!(io.extent)),
            Param::Choices => args.push(quote!(::mr_core::Chooses::choices(&*self))),
            Param::Timer => args.push(quote!(io.timer())),
            Param::Features | Param::Group(_) => unreachable!("refused by `written`"),
            Param::Input { role, takes, optional } => {
                let edge = taken(role);
                let role = quote_spanned!(role.span()=> In::#role);
                let (get, arg) = match (takes, optional) {
                    (Takes::Asked, false) => (quote!(::mr_parts::formed::taken::<#edge>(io, #role)), quote!(&#local)),
                    (Takes::Asked, true) => (quote!(::mr_parts::formed::taken_if::<#edge>(io, #role)), quote!(#local.as_ref())),
                    (Takes::Owned, false) => (quote!(::mr_parts::formed::owned::<#edge>(io, #role)), quote!(#local)),
                    (Takes::Owned, true) => (quote!(::mr_parts::formed::owned_if::<#edge>(io, #role)), quote!(#local)),
                    (Takes::Value(ty), false) => (quote!(io.read::<#ty>(#role)), quote!(#local)),
                    (Takes::Value(ty), true) => (quote!(io.read_if::<#ty>(#role)), quote!(#local)),
                };
                lets.push(quote!(let #local = #get;));
                args.push(arg);
            }
        }
    }
    let (name, gives, edge) = (&f.name, &f.gives, given(&f.gives));
    let made = match f.closure {
        true => quote!(<#edge as ::mr_parts::formed::Given<_>>::made(io, Self::#name(self, #(#args),*))),
        false => quote!(Self::#name(self, #(#args),*)),
    };
    quote! {{
        let made: #edge = {
            #(#lets)*
            #made
        };
        io.write::<#edge>(#gives, made);
    }}
}

/// Whether the attribute's own arguments leave the stand-alone form to the author
/// (`call = by_hand`).
fn by_hand(args: Tokens) -> Result<bool, Error> {
    if args.is_empty() {
        return Ok(false);
    }
    let said = args.to_string().replace(' ', "");
    match said == "call=by_hand" {
        true => Ok(true),
        false => Err(Error::new(args.span(), "`call = by_hand` (the author writes the stand-alone form) or nothing")),
    }
}

/// What stands beside the `impl` block `item`: its forms, its declaration and its stand-alone form.
fn written(args: Tokens, item: &mut ItemImpl) -> Result<Tokens, Error> {
    let by_hand = by_hand(args)?;
    if let Some((_, of, _)) = &item.trait_ {
        return Err(Error::new(of.span(), "the functions of a node stand in an `impl` block of its own"));
    }
    let mut functions = vec![];
    let mut errors: Option<Error> = None;
    for i in &mut item.items {
        let ImplItem::Fn(f) = i else { continue };
        match read(f) {
            Ok(Some(f)) => functions.push(f),
            Ok(None) => {}
            Err(e) => match &mut errors {
                Some(all) => all.combine(e),
                None => errors = Some(e),
            },
        }
    }
    if let Some(e) = errors {
        return Err(e);
    }
    let own = |f: &Function| f.params.iter().any(|p| matches!(p, Param::Features | Param::Group(_)));
    if let Some(f) = functions.iter().find(|f| !by_hand && own(f)) {
        let why = "the stand-alone form of a function taking features or a group is its author's: `#[mr_macros::functions(call = by_hand)]`";
        return Err(Error::new(f.name.span(), why));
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
        let names: Vec<String> = functions.iter().map(|f| format!("{}::{}", ty.to_token_stream().to_string().replace(' ', ""), f.name)).collect();
        let names = names.join(", ");
        quote! {
            /// The declaration `node` with its functions, as their signatures say, and their
            /// code in the native API `api`: these same functions.
            pub fn node(api: &'static str, node: ::mr_core::Node) -> ::mr_core::Node {
                node.formed(Self::forms(), api, ::core::option::Option::Some(concat!(module_path!(), "::{", #names, "}")))
            }
        }
    });
    let call = (!by_hand).then(|| {
        let arms = functions.iter().enumerate().map(|(k, f)| {
            let arm = arm(f);
            quote!(#k => #arm)
        });
        quote! {
            impl #of ::mr_core::DynInstance for #ty #bounds {
                fn call(&mut self, function: usize, io: &mut ::mr_core::Io) {
                    match function {
                        #(#arms)*
                        _ => unreachable!("it has no further function"),
                    }
                }
            }
        }
    });
    Ok(quote! {
        impl #of #ty #bounds {
            /// The form of each of its functions, read from its signature.
            pub fn forms() -> ::std::vec::Vec<::mr_core::Signature> {
                vec![#(#forms),*]
            }
            #node
        }
        #call
    })
}

/// See the crate's own text.
#[proc_macro_attribute]
pub fn functions(args: TokenStream, item: TokenStream) -> TokenStream {
    let mut item = syn::parse_macro_input!(item as ItemImpl);
    let beside = written(args.into(), &mut item).unwrap_or_else(|e| {
        // The attributes of the functions go even so: rustc knows none of them.
        for i in &mut item.items {
            if let ImplItem::Fn(f) = i {
                f.attrs.retain(|a| !a.path().is_ident("function"));
                unmarked(f);
            }
        }
        e.to_compile_error()
    });
    quote!(#item #beside).into()
}
