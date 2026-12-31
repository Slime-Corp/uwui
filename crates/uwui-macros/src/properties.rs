//! The derive of a kind's own properties, for the struct of any crate.

use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote};
use syn::ext::IdentExt;
use syn::{Data, DeriveInput, Expr, Field, Fields, Type};

/// What `Properties` generates for `input`: a constant for each field, by which code sets it, and the trait.
pub(crate) fn expand(input: &DeriveInput) -> syn::Result<Tokens> {
    let refused = |message: &str| Err(syn::Error::new_spanned(&input.ident, message));
    if !input.generics.params.is_empty() {
        return refused("`Properties` cannot be derived for a generic type");
    }
    let Data::Struct(data) = &input.data else {
        return refused("`Properties` is derived for a struct of named fields");
    };
    let Fields::Named(named) = &data.fields else {
        return refused("`Properties` is derived for a struct of named fields");
    };
    if named.named.is_empty() {
        return refused("a kind without a property of its own names none");
    }
    if named.named.len() > MOST {
        return refused("a kind has 64 properties of its own at most");
    }
    let ty = &input.ident;
    let (mut constants, mut tokens, mut specs, mut reads) = (vec![], vec![], vec![], vec![]);
    for (place, field) in named.named.iter().enumerate() {
        let place = u8::try_from(place).expect("64 at most");
        let Marks {
            kind,
            fallback,
            lays_out,
        } = marks(field)?;
        let ident = field.ident.as_ref().expect("a named field");
        let name = ident.unraw().to_string();
        let constant = format_ident!("{}", name.to_uppercase(), span = ident.span());
        let docs = field
            .attrs
            .iter()
            .filter(|attribute| attribute.path().is_ident("doc"));
        let vis = &field.vis;
        constants.push(quote! {
            #(#docs)*
            #[allow(dead_code)]
            #vis const #constant: ::uwui::behaviour::Property<#ty, #kind, #lays_out> =
                ::uwui::behaviour::Property::at(#place);
        });
        let token = format_ident!("__UWUI_{}", place);
        tokens.push(quote! {
            const #token: ::uwui::theme::Token<#kind> = ::uwui::theme::Token::new(#name, #fallback);
        });
        specs.push(quote! {
            ::uwui::behaviour::PropertySpec::new::<#ty>(#place, #lays_out, &#token)
        });
        reads.push(quote! { #ident: values.take::<#kind>() });
    }
    Ok(quote! {
        impl #ty {
            #(#constants)*
        }

        const _: () = {
            #(#tokens)*

            impl ::uwui::behaviour::Properties for #ty {
                const LIST: &'static [::uwui::behaviour::PropertySpec] = &[#(#specs),*];

                fn read(values: &mut ::uwui::behaviour::PropertyReader<'_>) -> Self {
                    Self { #(#reads),* }
                }
            }
        };
    })
}

/// The most properties that a kind has, which `uwui::behaviour::KindSpec::own` holds too.
const MOST: usize = 64;

/// What a field's `#[property(…)]` and its type say of it.
struct Marks {
    /// The kind of its token: `Length`.
    kind: Tokens,
    /// What it is where nothing sets it, a `Fallback`.
    fallback: Tokens,
    lays_out: bool,
}

fn marks(field: &Field) -> syn::Result<Marks> {
    let (mut measure, mut fallback, mut lays_out) = (None, None, false);
    for attribute in &field.attrs {
        if !attribute.path().is_ident("property") {
            continue;
        }
        attribute.parse_nested_meta(|meta| {
            let is = |name: &str| meta.path.is_ident(name);
            if is("lays_out") {
                lays_out = true;
            } else if is("length") || is("number") {
                if measure.is_some() {
                    return Err(meta.error("a number is marked once, `length` or `number`"));
                }
                measure = Some(is("length"));
            } else if is("default") || is("srgb") || is("token") {
                if fallback.is_some() {
                    return Err(meta.error("a property has one of `default`, `srgb` and `token`"));
                }
                let value: Expr = meta.value()?.parse()?;
                let variant = match () {
                    () if is("default") => quote! { Value(#value) },
                    () if is("srgb") => quote! { Srgb(#value) },
                    () => quote! { Token(&#value) },
                };
                fallback = Some(quote! { ::uwui::theme::Fallback::#variant });
            } else {
                return Err(meta.error(
                    "`property` takes `length` or `number`, `lays_out`, and one of `default`, `srgb` and \
                     `token`",
                ));
            }
            Ok(())
        })?;
    }
    let refused = |message| Err(syn::Error::new_spanned(&field.ty, message));
    let named = match &field.ty {
        Type::Path(path) => path.path.segments.last().map(|last| last.ident.to_string()),
        _ => None,
    };
    let kind = match (named.as_deref(), measure) {
        (Some("f32"), Some(true)) => quote! { ::uwui::theme::Length },
        (Some("f32"), Some(false)) => quote! { ::uwui::theme::Number },
        (Some("f32"), None) => {
            return refused(
                "a number is marked `#[property(length)]`, in logical pixels, or `#[property(number)]`, as a \
                 style sheet writes it",
            );
        }
        (_, Some(_)) => return refused("only an `f32` is marked `length` or `number`"),
        (Some("Color"), None) => quote! { ::uwui::color::Color },
        (Some("Duration"), None) => quote! { ::uwui::theme::Duration },
        _ => return refused("a property is an `f32`, a `Color` or a `std::time::Duration`"),
    };
    let Some(fallback) = fallback else {
        return refused(
            "a property says what it is where nothing sets it: `#[property(default = …)]`, `srgb = 0xRRGGBB` \
             for a color, or `token = …`",
        );
    };
    Ok(Marks {
        kind,
        fallback,
        lays_out,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_property_that_a_sheet_could_not_write_or_that_has_no_default_is_refused() {
        let cases: [(DeriveInput, &str); 11] = [
            (
                syn::parse_quote! { struct S { #[property(default = 1.0)] turn: f32 } },
                "#[property(length)]",
            ),
            (
                syn::parse_quote! { struct S { #[property(length, number, default = 1.0)] turn: f32 } },
                "marked once",
            ),
            (
                syn::parse_quote! { struct S { #[property(length, srgb = 0)] lit: Color } },
                "only an `f32`",
            ),
            (
                syn::parse_quote! { struct S { lit: Color } },
                "where nothing sets it",
            ),
            (
                syn::parse_quote! { struct S { #[property(srgb = 0, token = ACCENT)] lit: Color } },
                "one of `default`",
            ),
            (
                syn::parse_quote! { struct S { #[property(default = 0)] steps: u32 } },
                "an `f32`, a `Color`",
            ),
            (
                syn::parse_quote! { struct S { #[property(layout, default = 0)] steps: f32 } },
                "`property` takes",
            ),
            (syn::parse_quote! { struct S {} }, "names none"),
            (syn::parse_quote! { struct S(f32); }, "named fields"),
            (syn::parse_quote! { enum E { A } }, "named fields"),
            (
                syn::parse_quote! { struct S<T> { #[property(srgb = 0)] lit: Color } },
                "generic",
            ),
        ];
        for (input, why) in &cases {
            let refusal = expand(input).err().map(|error| error.to_string());
            assert!(
                refusal.as_deref().is_some_and(|text| text.contains(why)),
                "{why}: {refusal:?}"
            );
        }
        let fields = (0..=MOST).map(|at| {
            let name = format_ident!("p{at}");
            quote! { #[property(number, default = 0.0)] #name: f32 }
        });
        let many: DeriveInput = syn::parse_quote! { struct S { #(#fields),* } };
        assert!(expand(&many).is_err_and(|error| error.to_string().contains("at most")));
    }
}
