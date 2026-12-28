//! `#[derive(mr_macros::Wire)]`: a value's way over a connection (`mr_core`'s `wire::Wire`, for
//! that crate's own types), made from its declaration. A struct's fields are put and taken by
//! their types' own, in the order written; an enum's variant by its place in the declaration,
//! then its fields so.
use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote};
use syn::{Error, Fields, Item};

/// The names a pattern binds `fields` to, that pattern, and the fields taken out of a message.
fn of(fields: &Fields) -> (Vec<syn::Ident>, Tokens, Tokens) {
    let names: Vec<_> = fields.iter().enumerate().map(|(k, f)| f.ident.clone().unwrap_or_else(|| format_ident!("field_{k}"))).collect();
    let taken = quote!(crate::wire::Wire::take(message)?);
    match fields {
        Fields::Named(_) => (names.clone(), quote!({ #(#names),* }), quote!({ #(#names: #taken),* })),
        Fields::Unnamed(_) => {
            let each = names.iter().map(|_| &taken);
            (names.clone(), quote!((#(#names),*)), quote!((#(#each),*)))
        }
        Fields::Unit => (names, quote!(), quote!()),
    }
}

/// The `Wire` of `item`.
pub fn derived(item: &Item) -> Result<Tokens, Error> {
    let (name, put, take) = match item {
        Item::Struct(s) if s.generics.params.is_empty() => {
            let (names, bound, taken) = of(&s.fields);
            let put = quote! {
                let Self #bound = self;
                #(let message = crate::wire::Wire::put(#names, message);)*
                message
            };
            (&s.ident, put, quote!(Ok(Self #taken)))
        }
        Item::Enum(e) if e.generics.params.is_empty() => {
            let (mut puts, mut takes) = (vec![], vec![]);
            for (k, v) in (0u32..).zip(&e.variants) {
                let (variant, (names, bound, taken)) = (&v.ident, of(&v.fields));
                puts.push(quote! {
                    Self::#variant #bound => {
                        let message = message.u32(#k);
                        #(let message = crate::wire::Wire::put(#names, message);)*
                        message
                    }
                });
                takes.push(quote!(#k => Self::#variant #taken));
            }
            let none = format!("no `{}` of that number", e.ident);
            let take = quote! {
                Ok(match message.u32()? {
                    #(#takes,)*
                    _ => return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, #none)),
                })
            };
            (&e.ident, quote!(match self { #(#puts)* }), take)
        }
        other => return Err(Error::new_spanned(other, "a struct or an enum without generics")),
    };
    Ok(quote! {
        impl crate::wire::Wire for #name {
            fn put(&self, message: crate::wire::Out) -> crate::wire::Out {
                #put
            }
            fn take(message: &mut crate::wire::In) -> std::io::Result<Self> {
                #take
            }
        }
    })
}
