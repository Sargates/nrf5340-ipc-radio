use proc_macro::TokenStream;
use quote::quote;
use syn::{parse_macro_input, LitStr, parse::Parser, Error, Expr, ExprLit, Lit, Token};


#[cfg(feature = "app")]
const CORE_NAME: &'static str = "[app]  ";
#[cfg(feature = "net")]
const CORE_NAME: &'static str = "[net]  ";

#[cfg(not(any(feature = "app", feature = "net")))]
const CORE_NAME: &'static str = "";

fn with_core_name(input: LitStr) -> LitStr {
    let wrapped = format!("[{}]  {}", CORE_NAME, input.value());
    LitStr::new(&wrapped, input.span())
}

fn formatted_to_literal(input: TokenStream) -> syn::Result<Option<(LitStr, Vec<Expr>)>> {
    let args = syn::punctuated::Punctuated::<syn::Expr, Token![,]>::parse_terminated.parse(input.into())?;
    let mut iter = args.into_iter();
    let Some(first) = iter.next() else {
        return Ok(None);
    };

    let fmt: LitStr = match first {
        Expr::Lit(ExprLit { lit: Lit::Str(s), .. }) => s.clone(),
        other => {
            return Err(Error::new_spanned(other, "expected a string literal as the format string"));
        }
    };

    let fmt = with_core_name(fmt);

    let rest: Vec<Expr> = iter.collect();

    Ok(Some((fmt, rest)))
}

#[proc_macro]
pub fn assert(input: TokenStream) -> TokenStream {
    let lit = parse_macro_input!(input as LitStr);
    let input = with_core_name(lit);
    quote! {
        {
            #[cfg(not(feature = "defmt"))]
            ::core::assert!(#input);
            #[cfg(feature = "defmt")]
            ::defmt::assert!(#input);
        }
    }
    .into()
}

#[proc_macro]
pub fn assert_eq(input: TokenStream) -> TokenStream {
    let lit = parse_macro_input!(input as LitStr);
    let input = with_core_name(lit);
    quote! {
        {
            #[cfg(not(feature = "defmt"))]
            ::core::assert_eq!(#input);
            #[cfg(feature = "defmt")]
            ::defmt::assert_eq!(#input);
        }
    }
    .into()
}

#[proc_macro]
pub fn assert_ne(input: TokenStream) -> TokenStream {
    let lit = parse_macro_input!(input as LitStr);
    let input = with_core_name(lit);
    quote! {
        {
            #[cfg(not(feature = "defmt"))]
            ::core::assert_ne!(#input);
            #[cfg(feature = "defmt")]
            ::defmt::assert_ne!(#input);
        }
    }
    .into()
}

#[proc_macro]
pub fn debug_assert(input: TokenStream) -> TokenStream {
    let lit = parse_macro_input!(input as LitStr);
    let input = with_core_name(lit);
    quote! {
        {
            #[cfg(not(feature = "defmt"))]
            ::core::debug_assert!(#input);
            #[cfg(feature = "defmt")]
            ::defmt::debug_assert!(#input);
        }
    }
    .into()
}

#[proc_macro]
pub fn debug_assert_eq(input: TokenStream) -> TokenStream {
    let lit = parse_macro_input!(input as LitStr);
    let input = with_core_name(lit);
    quote! {
        {
            #[cfg(not(feature = "defmt"))]
            ::core::debug_assert_eq!(#input);
            #[cfg(feature = "defmt")]
            ::defmt::debug_assert_eq!(#input);
        }
    }
    .into()
}

#[proc_macro]
pub fn debug_assert_ne(input: TokenStream) -> TokenStream {
    let lit = parse_macro_input!(input as LitStr);
    let input = with_core_name(lit);
    quote! {
        {
            #[cfg(not(feature = "defmt"))]
            ::core::debug_assert_ne!(#input);
            #[cfg(feature = "defmt")]
            ::defmt::debug_assert_ne!(#input);
        }
    }
    .into()
}

#[proc_macro]
pub fn todo(input: TokenStream) -> TokenStream {
    let input = if !input.is_empty() {
        let lit = parse_macro_input!(input as LitStr);
        let lit = with_core_name(lit);
        quote! { #lit }
    } else {
        quote!{ "not yet implemented" }
    };

    quote! {
        {
            #[cfg(not(feature = "defmt"))]
            ::core::todo!(#input);
            #[cfg(feature = "defmt")]
            ::defmt::todo!(#input);
        }
    }
    .into()
}

#[proc_macro]
pub fn unreachable(input: TokenStream) -> TokenStream {
    let input = if !input.is_empty() {
        let lit = parse_macro_input!(input as LitStr);
        let lit = with_core_name(lit);
        quote! { #lit }
    } else {
        quote!{ "internal error: entered unreachable code" }
    };
    quote! {
        {
            #[cfg(not(feature = "defmt"))]
            ::core::unreachable!(#input);
            #[cfg(feature = "defmt")]
            ::defmt::unreachable!(#input);
        }
    }
    .into()
}

#[proc_macro]
pub fn panic(input: TokenStream) -> TokenStream {
    let lit = parse_macro_input!(input as LitStr);
    let input = with_core_name(lit);
    quote! {
        {
            #[cfg(not(feature = "defmt"))]
            ::core::panic!(#input);
            #[cfg(feature = "defmt")]
            ::defmt::panic!(#input);
        }
    }
    .into()
}

#[proc_macro]
pub fn trace(input: TokenStream) -> TokenStream {
    let opt = match formatted_to_literal(input) {
        Ok(lit) => lit,
        Err(e) => return e.to_compile_error().into(),
    };
    let tokens: proc_macro2::TokenStream = match opt {
        Some((fmt, rest)) => quote! { #fmt, #(#rest),* }.into(),
        None => quote!{ () }.into()
    };
    quote! {
        {
            #[cfg(not(feature = "defmt"))]
            { () }
            #[cfg(feature = "defmt")]
            ::defmt::trace!(#tokens);
        }
    }
    .into()
}

#[proc_macro]
pub fn debug(input: TokenStream) -> TokenStream {
    let opt = match formatted_to_literal(input) {
        Ok(lit) => lit,
        Err(e) => return e.to_compile_error().into(),
    };
    let tokens: proc_macro2::TokenStream = match opt {
        Some((fmt, rest)) => quote! { #fmt, #(#rest),* }.into(),
        None => quote!{ () }.into()
    };
    quote! {
        {
            #[cfg(not(feature = "defmt"))]
            { () }
            #[cfg(feature = "defmt")]
            ::defmt::debug!(#tokens);
        }
    }
    .into()
}

#[proc_macro]
pub fn info(input: TokenStream) -> TokenStream {
    let opt = match formatted_to_literal(input) {
        Ok(lit) => lit,
        Err(e) => return e.to_compile_error().into(),
    };
    let tokens: proc_macro2::TokenStream = match opt {
        Some((fmt, rest)) => quote! { #fmt, #(#rest),* }.into(),
        None => quote!{ () }.into()
    };
    quote! {
        {
            #[cfg(not(feature = "defmt"))]
            { () }
            #[cfg(feature = "defmt")]
            ::defmt::info!(#tokens);
        }
    }
    .into()
}

#[proc_macro]
pub fn warn(input: TokenStream) -> TokenStream {
    let opt = match formatted_to_literal(input) {
        Ok(lit) => lit,
        Err(e) => return e.to_compile_error().into(),
    };
    let tokens: proc_macro2::TokenStream = match opt {
        Some((fmt, rest)) => quote! { #fmt, #(#rest),* }.into(),
        None => quote!{ () }.into()
    };
    quote! {
        {
            #[cfg(not(feature = "defmt"))]
            { () }
            #[cfg(feature = "defmt")]
            ::defmt::warn!(#tokens);
        }
    }
    .into()
}

#[proc_macro]
pub fn error(input: TokenStream) -> TokenStream {
    let opt = match formatted_to_literal(input) {
        Ok(lit) => lit,
        Err(e) => return e.to_compile_error().into(),
    };
    let tokens: proc_macro2::TokenStream = match opt {
        Some((fmt, rest)) => quote! { #fmt, #(#rest),* }.into(),
        None => quote!{ () }.into()
    };
    quote! {
        {
            #[cfg(not(feature = "defmt"))]
            { () }
            #[cfg(feature = "defmt")]
            ::defmt::error!(#tokens);
        }
    }
    .into()
}
