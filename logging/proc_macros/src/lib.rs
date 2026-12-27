use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::{LitStr, parse::Parser, Expr, ExprLit, Lit, Token, punctuated::*};

const CORE_NAME: &'static str =
    if      cfg!(feature = "app") { "app" }
    else if cfg!(feature = "net") { "net" }
    else                          { "" }
;

fn with_core_name(input: LitStr) -> LitStr {
    let wrapped = format!("[{}]  {}", CORE_NAME, input.value());
    LitStr::new(&wrapped, input.span())
}

#[proc_macro]
pub fn assert(input: TokenStream) -> TokenStream {
    expand_defmt_assert("assert", input.into())
        .unwrap_or_else(|e| e.to_compile_error())
        .into()
}
#[proc_macro]
pub fn debug_assert(input: TokenStream) -> TokenStream {
    expand_defmt_assert("debug_assert", input.into())
        .unwrap_or_else(|e| e.to_compile_error())
        .into()
}
fn expand_defmt_assert(fcn: &'static str, input: TokenStream2) -> syn::Result<TokenStream2> {
    let args = Punctuated::<Expr, Token![,]>::parse_terminated.parse2(input)?;
    let mut iter = args.into_iter();

    let fcn = quote::format_ident!("{}", fcn);

    let cond = iter.next().ok_or_else(|| {
        syn::Error::new(proc_macro2::Span::call_site(), "expected a condition")
    })?;
    let mut rest: Vec<Expr> = iter.collect();

    if let Some(Expr::Lit(ExprLit { lit: Lit::Str(s), .. })) = rest.first().cloned() {
        rest[0] = Expr::Lit(ExprLit {
            attrs: vec![],
            lit: Lit::Str(with_core_name(s)),
        });
    }

    if cfg!(feature = "defmt") {
        Ok(quote! { ::defmt::#fcn!(#cond #(, #rest)*); })
    } else {
        Ok(quote! { ::core::#fcn!(#cond #(, #rest)*); })
    }
}

#[proc_macro]
pub fn assert_eq(input: TokenStream) -> TokenStream {
    expand_defmt_equality("assert_eq", input.into())
        .unwrap_or_else(|e| e.to_compile_error())
        .into()
}
#[proc_macro]
pub fn assert_ne(input: TokenStream) -> TokenStream {
    expand_defmt_equality("assert_ne", input.into())
        .unwrap_or_else(|e| e.to_compile_error())
        .into()
}
#[proc_macro]
pub fn debug_assert_eq(input: TokenStream) -> TokenStream {
    expand_defmt_equality("debug_assert_eq", input.into())
        .unwrap_or_else(|e| e.to_compile_error())
        .into()
}

#[proc_macro]
pub fn debug_assert_ne(input: TokenStream) -> TokenStream {
    expand_defmt_equality("debug_assert_ne", input.into())
        .unwrap_or_else(|e| e.to_compile_error())
        .into()
}

fn expand_defmt_equality(fcn: &'static str, input: TokenStream2) -> syn::Result<TokenStream2> {
    let args = Punctuated::<Expr, Token![,]>::parse_terminated.parse2(input)?;
    let mut iter = args.into_iter();

    let fcn = quote::format_ident!("{}", fcn);

    let first = iter.next().ok_or_else(|| {
        syn::Error::new(proc_macro2::Span::call_site(), "expected a value")
    })?;
    let second = iter.next().ok_or_else(|| {
        syn::Error::new(proc_macro2::Span::call_site(), "expected a value")
    })?;
    let mut rest: Vec<Expr> = iter.collect();

    // Prefix the format string if one was given as a string literal.
    if let Some(Expr::Lit(ExprLit { lit: Lit::Str(s), .. })) = rest.first().cloned() {
        rest[0] = Expr::Lit(ExprLit {
            attrs: vec![],
            lit: Lit::Str(with_core_name(s)),
        });
    }

    if cfg!(feature = "defmt") {
        Ok(quote! { ::defmt::#fcn!(#first, #second #(, #rest)*); })
    } else {
        Ok(quote! { ::core::#fcn!(#first, #second #(, #rest)*); })
    }
}


#[proc_macro]
pub fn todo(input: TokenStream) -> TokenStream {
    expand_optional_defmt_macro("todo", input.into())
        .unwrap_or_else(|e| e.to_compile_error())
        .into()
}

#[proc_macro]
pub fn unreachable(input: TokenStream) -> TokenStream {
    expand_optional_defmt_macro("unreachable", input.into())
        .unwrap_or_else(|e| e.to_compile_error())
        .into()
}

#[proc_macro]
pub fn panic(input: TokenStream) -> TokenStream {
    expand_optional_defmt_macro("panic", input.into())
        .unwrap_or_else(|e| e.to_compile_error())
        .into()
}
fn expand_optional_defmt_macro(fcn: &'static str, input: TokenStream2) -> syn::Result<TokenStream2> {
    let args = Punctuated::<Expr, Token![,]>::parse_terminated.parse2(input)?;
    let mut args: Vec<Expr> = args.into_iter().collect();

    let fcn = quote::format_ident!("{}", fcn);

    if let Some(Expr::Lit(ExprLit { lit: Lit::Str(s), .. })) = args.first_mut() {
        *s = with_core_name(s.clone());
    }

    if cfg!(feature = "defmt") {
        Ok(quote! { ::defmt::#fcn!(#(#args),*) })
    } else {
        Ok(quote! { ::core::#fcn!(#(#args),*) })
    }
}


#[proc_macro]
pub fn trace(input: TokenStream) -> TokenStream {
    expand_defmt_macro("trace", input.into())
        .unwrap_or_else(|e| e.to_compile_error())
        .into()
}

#[proc_macro]
pub fn debug(input: TokenStream) -> TokenStream {
    expand_defmt_macro("debug", input.into())
        .unwrap_or_else(|e| e.to_compile_error())
        .into()
}

#[proc_macro]
pub fn info(input: TokenStream) -> TokenStream {
    expand_defmt_macro("info", input.into())
        .unwrap_or_else(|e| e.to_compile_error())
        .into()
}

#[proc_macro]
pub fn warn(input: TokenStream) -> TokenStream {
    expand_defmt_macro("warn", input.into())
        .unwrap_or_else(|e| e.to_compile_error())
        .into()
}

#[proc_macro]
pub fn error(input: TokenStream) -> TokenStream {
    expand_defmt_macro("error", input.into())
        .unwrap_or_else(|e| e.to_compile_error())
        .into()
}

fn expand_defmt_macro(fcn: &'static str, input: TokenStream2) -> syn::Result<TokenStream2> {
    let args = Punctuated::<Expr, Token![,]>::parse_terminated.parse2(input)?;
    let mut iter = args.into_iter();

    let fcn = quote::format_ident!("{}", fcn);

    let mut fmt = iter.next().ok_or_else(|| {
        syn::Error::new(proc_macro2::Span::call_site(), "expected a string literal")
    })?;
    let args: Vec<Expr> = iter.collect();

    if let Expr::Lit(ExprLit { lit: Lit::Str(s), .. }) = fmt.clone() {
        fmt = Expr::Lit(ExprLit {
            attrs: vec![],
            lit: Lit::Str(with_core_name(s)),
        });
    }

    if cfg!(feature = "defmt") {
        Ok(quote! { ::defmt::#fcn!(#fmt #(, #args)*); })
    } else {
        Ok(quote! { () })
    }
}

