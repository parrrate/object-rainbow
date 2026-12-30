//! `#[derive(...)]`s for [`object-rainbow`](<https://docs.rs/object-rainbow>).

use std::collections::BTreeSet;

use darling::{FromDeriveInput, FromMeta, util::SpannedValue};
use proc_macro::TokenStream;
use proc_macro2::Span;
use quote::{ToTokens, quote, quote_spanned};
use syn::{
    Attribute, DeriveInput, Error, Expr, FnArg, GenericParam, Generics, Ident, ImplItem, Item,
    ItemTrait, LitStr, TraitItem, Type, WherePredicate, parse_macro_input, parse_quote,
    parse_quote_spanned, spanned::Spanned,
};

use self::{
    contains_generics::{GContext, type_contains_generics},
    object_data::ObjectData,
};

mod contains_generics;
mod object_data;

/// leave all hope
fn bounds_g(generics: &Generics) -> BTreeSet<Ident> {
    generics
        .params
        .iter()
        .filter_map(|param| match param {
            GenericParam::Lifetime(_) => None,
            GenericParam::Type(param) => Some(&param.ident),
            GenericParam::Const(param) => Some(&param.ident),
        })
        .cloned()
        .collect()
}

fn derive(
    input: proc_macro::TokenStream,
    f: impl FnOnce(DeriveInput) -> syn::Result<proc_macro2::TokenStream>,
) -> proc_macro::TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    f(input).unwrap_or_else(Error::into_compile_error).into()
}

#[derive(Debug, FromMeta)]
#[darling(derive_syn_parse)]
struct RainbowArgs {
    #[darling(default)]
    remote: Option<Type>,
    #[darling(default)]
    untagged: SpannedValue<bool>,
}

fn parse_for(name: &Ident, attrs: &[Attribute]) -> proc_macro2::TokenStream {
    for attr in attrs {
        if attr_str(attr).as_deref() == Some("rainbow") {
            match attr.parse_args::<RainbowArgs>() {
                Ok(RainbowArgs { remote, .. }) => {
                    if let Some(remote) = remote {
                        return remote.to_token_stream();
                    }
                }
                Err(e) => return e.into_compile_error(),
            }
        }
    }
    name.to_token_stream()
}

fn parse_untagged(attrs: &[Attribute]) -> syn::Result<Option<SpannedValue<bool>>> {
    let mut u = None;
    for attr in attrs {
        if attr_str(attr).as_deref() == Some("rainbow") {
            let RainbowArgs { untagged, .. } = attr.parse_args()?;
            if *untagged {
                u = Some(untagged);
            }
        }
    }
    Ok(u)
}

/// ```rust
/// use object_rainbow::{InlineOutput, ToOutput};
///
/// #[derive(ToOutput)]
/// struct Three<A, B, C> {
///     a: A,
///     b: B,
///     c: C,
/// }
///
/// object_rainbow::assert_impl!(
///     impl<A, B, C> ToOutput for Three<A, B, C>
///     where
///         A: InlineOutput,
///         B: InlineOutput,
///         C: ToOutput,
///     {}
/// );
/// ```
#[proc_macro_derive(ToOutput, attributes(rainbow, output))]
pub fn derive_to_output(input: TokenStream) -> TokenStream {
    derive(input, |input| {
        let name = input.ident;
        let generics = bounds_to_output(input.generics, &(&input.data).try_into()?, &input.attrs)?;
        let to_output = gen_to_output(&(&input.data).try_into()?, &input.attrs)?;
        let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();
        let target = parse_for(&name, &input.attrs);
        Ok(quote! {
            #[automatically_derived]
            impl #impl_generics ::object_rainbow::ToOutput for #target #ty_generics #where_clause {
                fn to_output(
                    &self,
                    output: &mut (impl ?::core::marker::Sized + ::object_rainbow::Output),
                ) {
                    #to_output
                }
            }
        })
    })
}

#[derive(Debug, FromMeta)]
#[darling(derive_syn_parse)]
struct ContainerOutputArgs {
    #[darling(default)]
    unchecked: bool,
    #[darling(default)]
    bound: Option<LitStr>,
    #[darling(default)]
    auto: Option<Type>,
}

#[derive(Debug, FromMeta)]
#[darling(derive_syn_parse)]
struct FieldOutputArgs {
    #[darling(default)]
    unchecked: bool,
}

fn parse_output_bounds(attrs: &[Attribute]) -> syn::Result<(bool, Vec<WherePredicate>, Vec<Type>)> {
    let mut u = false;
    let mut wheres = Vec::new();
    let mut a = Vec::new();
    for attr in attrs {
        if attr_str(attr).as_deref() == Some("output") {
            let ContainerOutputArgs {
                unchecked,
                bound,
                auto,
            } = attr.parse_args()?;
            if unchecked {
                u = true;
            }
            if let Some(bound) = bound {
                wheres.push(bound.parse()?);
            }
            a.extend(auto);
        }
    }
    Ok((u, wheres, a))
}

fn bounds_to_output(
    mut generics: Generics,
    data: &ObjectData,
    attrs: &[Attribute],
) -> syn::Result<Generics> {
    let (u, wheres, auto) = parse_output_bounds(attrs)?;
    let g = &bounds_g(&generics);
    match data {
        ObjectData::Struct(data) => {
            let last_at = data.fields.len().saturating_sub(1);
            'field: for (i, f) in data.fields.iter().enumerate() {
                let last = i == last_at;
                let ty = &f.ty;
                let tr = if last {
                    quote!(::object_rainbow::ToOutput)
                } else {
                    quote!(::object_rainbow::InlineOutput)
                };
                for attr in &f.attrs {
                    if attr_str(attr).as_deref() == Some("output") {
                        let FieldOutputArgs { unchecked, .. } = attr.parse_args()?;
                        if unchecked {
                            continue 'field;
                        }
                    }
                }
                if u {
                    continue 'field;
                }
                if !last || type_contains_generics(GContext { g, always: false }, ty) {
                    generics.make_where_clause().predicates.push(
                        parse_quote_spanned! { ty.span() =>
                            #ty: #tr
                        },
                    );
                }
            }
        }
        ObjectData::Enum(data) => {
            for v in data.variants.iter() {
                let last_at = v.fields.len().saturating_sub(1);
                'field: for (i, f) in v.fields.iter().enumerate() {
                    let last = i == last_at;
                    let ty = &f.ty;
                    let tr = if last {
                        quote!(::object_rainbow::ToOutput)
                    } else {
                        quote!(::object_rainbow::InlineOutput)
                    };
                    for attr in &f.attrs {
                        if attr_str(attr).as_deref() == Some("output") {
                            let FieldOutputArgs { unchecked, .. } = attr.parse_args()?;
                            if unchecked {
                                continue 'field;
                            }
                        }
                    }
                    if u {
                        continue 'field;
                    }
                    if !last || type_contains_generics(GContext { g, always: false }, ty) {
                        generics.make_where_clause().predicates.push(
                            parse_quote_spanned! { ty.span() =>
                                #ty: #tr
                            },
                        );
                    }
                }
            }
        }
    }
    for bound in wheres {
        generics.make_where_clause().predicates.push(bound);
    }
    for auto in auto {
        generics
            .make_where_clause()
            .predicates
            .push(parse_quote_spanned! { auto.span() =>
                #auto: ::object_rainbow::ToOutput
            });
    }
    Ok(generics)
}

fn fields_to_output(fields: &syn::Fields) -> proc_macro2::TokenStream {
    match fields {
        syn::Fields::Named(fields) => {
            let let_self = fields.named.iter().map(|f| f.ident.as_ref().unwrap());
            let to_output = let_self.clone().zip(fields.named.iter()).map(|(i, f)| {
                quote_spanned! { f.ty.span() =>
                    #i.to_output(output)
                }
            });
            quote! {
                { #(#let_self),* } => {
                    #(#to_output);*
                }
            }
        }
        syn::Fields::Unnamed(fields) => {
            let let_self = fields
                .unnamed
                .iter()
                .enumerate()
                .map(|(i, f)| Ident::new(&format!("field{i}"), f.ty.span()));
            let to_output = let_self.clone().zip(fields.unnamed.iter()).map(|(i, f)| {
                quote_spanned! { f.ty.span() =>
                    #i.to_output(output)
                }
            });
            quote! {
                (#(#let_self),*) => {
                    #(#to_output);*
                }
            }
        }
        syn::Fields::Unit => quote! {
            { .. } => {}
        },
    }
}

fn gen_to_output(data: &ObjectData, attrs: &[Attribute]) -> syn::Result<proc_macro2::TokenStream> {
    let untagged = parse_untagged(attrs)?;
    match data {
        ObjectData::Struct(data) => {
            let arm = fields_to_output(&data.fields);
            Ok(quote! {
                match self {
                    Self #arm
                }
            })
        }
        ObjectData::Enum(data) => {
            if data.variants.is_empty() {
                return Ok(quote! {});
            }
            let to_output = data.variants.iter().map(|v| {
                let ident = &v.ident;
                let arm = fields_to_output(&v.fields);
                quote! { Self::#ident #arm }
            });
            let tagged = if untagged.is_none() {
                quote! {
                    let kind = ::object_rainbow::Enum::kind(self);
                    let tag = ::object_rainbow::enumkind::EnumKind::to_tag(kind);
                    tag.to_output(output);
                }
            } else {
                quote! {}
            };
            Ok(quote! {
                #tagged
                match self {
                    #(#to_output)*
                }
            })
        }
    }
}

/// ```rust
/// use object_rainbow::{InlineOutput, ToOutput};
///
/// #[derive(ToOutput, InlineOutput)]
/// struct Three<A, B, C> {
///     a: A,
///     b: B,
///     c: C,
/// }
///
/// object_rainbow::assert_impl!(
///     impl<A, B, C> InlineOutput for Three<A, B, C>
///     where
///         A: InlineOutput,
///         B: InlineOutput,
///         C: InlineOutput,
///     {}
/// );
/// ```
#[proc_macro_derive(InlineOutput)]
pub fn derive_inline_output(input: TokenStream) -> TokenStream {
    derive(input, |input| {
        let name = input.ident;
        let generics =
            bounds_inline_output(input.generics, &(&input.data).try_into()?, &input.attrs)?;
        let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();
        let target = parse_for(&name, &input.attrs);
        Ok(quote! {
            #[automatically_derived]
            impl #impl_generics ::object_rainbow::InlineOutput for #target #ty_generics
            #where_clause
            {}
        })
    })
}

fn bounds_inline_output(
    mut generics: Generics,
    data: &ObjectData,
    attrs: &[Attribute],
) -> syn::Result<Generics> {
    let (u, wheres, auto) = parse_output_bounds(attrs)?;
    match data {
        ObjectData::Struct(data) => {
            'field: for f in data.fields.iter() {
                let ty = &f.ty;
                for attr in &f.attrs {
                    if attr_str(attr).as_deref() == Some("output") {
                        let FieldOutputArgs { unchecked, .. } = attr.parse_args()?;
                        if unchecked {
                            continue 'field;
                        }
                    }
                }
                if u {
                    continue 'field;
                }
                generics
                    .make_where_clause()
                    .predicates
                    .push(parse_quote_spanned! { ty.span() =>
                        #ty: ::object_rainbow::InlineOutput
                    });
            }
        }
        ObjectData::Enum(data) => {
            for v in data.variants.iter() {
                'field: for f in v.fields.iter() {
                    let ty = &f.ty;
                    for attr in &f.attrs {
                        if attr_str(attr).as_deref() == Some("output") {
                            let FieldOutputArgs { unchecked, .. } = attr.parse_args()?;
                            if unchecked {
                                continue 'field;
                            }
                        }
                    }
                    if u {
                        continue 'field;
                    }
                    generics.make_where_clause().predicates.push(
                        parse_quote_spanned! { ty.span() =>
                            #ty: ::object_rainbow::InlineOutput
                        },
                    );
                }
            }
        }
    }
    for bound in wheres {
        generics.make_where_clause().predicates.push(bound);
    }
    for auto in auto {
        generics
            .make_where_clause()
            .predicates
            .push(parse_quote_spanned! { auto.span() =>
                #auto: ::object_rainbow::InlineOutput
            });
    }
    Ok(generics)
}

#[proc_macro_derive(ByteOrd)]
pub fn derive_byte_ord(input: TokenStream) -> TokenStream {
    derive(input, |input| {
        let name = input.ident;
        let generics = bounds_byte_ord(input.generics, &(&input.data).try_into()?)?;
        let bytes_cmp = gen_bytes_cmp(&(&input.data).try_into()?)?;
        let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();
        let target = parse_for(&name, &input.attrs);
        Ok(quote! {
            #[automatically_derived]
            impl #impl_generics ::object_rainbow::ByteOrd for #target #ty_generics #where_clause {
                #[allow(nonstandard_style)]
                fn bytes_cmp(&self, other: &Self) -> ::core::cmp::Ordering {
                    #bytes_cmp
                }
            }
        })
    })
}

fn bounds_byte_ord(mut generics: Generics, data: &ObjectData) -> syn::Result<Generics> {
    let g = &bounds_g(&generics);
    match data {
        ObjectData::Struct(data) => {
            'field: for f in data.fields.iter() {
                let ty = &f.ty;
                let tr = quote!(::object_rainbow::ByteOrd);
                for attr in &f.attrs {
                    if attr_str(attr).as_deref() == Some("output") {
                        let FieldOutputArgs { unchecked, .. } = attr.parse_args()?;
                        if unchecked {
                            continue 'field;
                        }
                    }
                }
                if type_contains_generics(GContext { g, always: false }, ty) {
                    generics.make_where_clause().predicates.push(
                        parse_quote_spanned! { ty.span() =>
                            #ty: #tr
                        },
                    );
                }
            }
        }
        ObjectData::Enum(data) => {
            for v in data.variants.iter() {
                'field: for f in v.fields.iter() {
                    let ty = &f.ty;
                    let tr = quote!(::object_rainbow::ByteOrd);
                    for attr in &f.attrs {
                        if attr_str(attr).as_deref() == Some("output") {
                            let FieldOutputArgs { unchecked, .. } = attr.parse_args()?;
                            if unchecked {
                                continue 'field;
                            }
                        }
                    }
                    if type_contains_generics(GContext { g, always: false }, ty) {
                        generics.make_where_clause().predicates.push(
                            parse_quote_spanned! { ty.span() =>
                                #ty: #tr
                            },
                        );
                    }
                }
            }
            generics.make_where_clause().predicates.push(parse_quote! {
                <
                    <Self as ::object_rainbow::Enum>::Kind
                    as
                ::object_rainbow::enumkind::EnumKind
                >::Tag:
                    ::object_rainbow::ByteOrd + ::object_rainbow::InlineOutput
            });
        }
    }
    generics.make_where_clause().predicates.push(parse_quote! {
        Self: ::core::cmp::PartialOrd + ::object_rainbow::ToOutput
    });
    Ok(generics)
}

fn let_self_other(fields: &syn::Fields, prefix: &str) -> proc_macro2::TokenStream {
    match fields {
        syn::Fields::Named(fields) => {
            let fragments = fields.named.iter().map(|f| {
                let ident = f.ident.as_ref().unwrap();
                let prefixed_ident = Ident::new(&format!("{prefix}{ident}"), f.ty.span());
                let colon = f.colon_token.unwrap();
                quote! { #ident #colon #prefixed_ident }
            });
            quote! { {#(#fragments),*} }
        }
        syn::Fields::Unnamed(fields) => {
            let fragments = fields.unnamed.iter().enumerate().map(|(i, f)| {
                let prefixed_ident = Ident::new(&format!("{prefix}{i}"), f.ty.span());
                quote! { #prefixed_ident }
            });
            quote! { (#(#fragments),*) }
        }
        syn::Fields::Unit => quote! { { .. } },
    }
}

fn bytes_cmp_self_other(fields: &syn::Fields) -> proc_macro2::TokenStream {
    let then = match fields {
        syn::Fields::Named(fields) => {
            let fragments = fields.named.iter().map(|f| {
                let ident = f.ident.as_ref().unwrap();
                let self_ident = Ident::new(&format!("__self_{ident}"), f.ty.span());
                let other_ident = Ident::new(&format!("__other_{ident}"), f.ty.span());
                quote! { .then_with(|| ::object_rainbow::ByteOrd::bytes_cmp(#self_ident, #other_ident)) }
            });
            quote! { #(#fragments)* }
        }
        syn::Fields::Unnamed(fields) => {
            let fragments = fields.unnamed.iter().enumerate().map(|(i, f)| {
                let self_ident = Ident::new(&format!("__self_{i}"), f.ty.span());
                let other_ident = Ident::new(&format!("__other_{i}"), f.ty.span());
                quote! { .then_with(|| ::object_rainbow::ByteOrd::bytes_cmp(#self_ident, #other_ident)) }
            });
            quote! { #(#fragments)* }
        }
        syn::Fields::Unit => quote! {},
    };
    quote! { ::core::cmp::Ordering::Equal #then }
}

fn gen_bytes_cmp(data: &ObjectData) -> syn::Result<proc_macro2::TokenStream> {
    match data {
        ObjectData::Struct(data) => {
            let let_self = let_self_other(&data.fields, "__self_");
            let let_other = let_self_other(&data.fields, "__other_");
            let bytes_cmp = bytes_cmp_self_other(&data.fields);
            Ok(quote! {
                match (self, other) {
                    (Self #let_self, Self #let_other) => #bytes_cmp,
                }
            })
        }
        ObjectData::Enum(data) => {
            let arms = data.variants.iter().map(|variant| {
                let ident = &variant.ident;
                let let_self = let_self_other(&variant.fields, "__self_");
                let let_other = let_self_other(&variant.fields, "__other_");
                let bytes_cmp = bytes_cmp_self_other(&variant.fields);
                quote! {
                    (Self::#ident #let_self, Self::#ident #let_other) => #bytes_cmp,
                    (Self::#ident { .. }, _) => ::core::cmp::Ordering::Less,
                    (_, Self::#ident { .. }) => ::core::cmp::Ordering::Greater,
                }
            });
            Ok(quote! {
                match (self, other) {
                    #(#arms)*
                }
            })
        }
    }
}

/// ```rust
/// use object_rainbow::ListHashes;
///
/// #[derive(ListHashes)]
/// struct Three<A, B, C> {
///     a: A,
///     b: B,
///     c: C,
/// }
///
/// object_rainbow::assert_impl!(
///     impl<A, B, C> ListHashes for Three<A, B, C>
///     where
///         A: ListHashes,
///         B: ListHashes,
///         C: ListHashes,
///     {}
/// );
/// ```
#[proc_macro_derive(ListHashes, attributes(topology, rainbow, hashes))]
pub fn derive_list_hashes(input: TokenStream) -> TokenStream {
    derive(input, |input| {
        let name = input.ident;
        let generics = input.generics.clone();
        let (_, ty_generics, _) = generics.split_for_impl();
        let generics =
            bounds_list_hashes(input.generics, &(&input.data).try_into()?, &input.attrs)?;
        let list_hashes = gen_list_hashes(&(&input.data).try_into()?, &input.attrs)?;
        let (impl_generics, _, where_clause) = generics.split_for_impl();
        let target = parse_for(&name, &input.attrs);
        Ok(quote! {
            #[automatically_derived]
            impl #impl_generics ::object_rainbow::ListHashes for #target #ty_generics
            #where_clause
            {
                fn list_hashes(
                    &self,
                    visitor: &mut (impl ?::core::marker::Sized + FnMut(::object_rainbow::Hash)),
                ) {
                    #list_hashes
                }
            }
        })
    })
}

#[derive(Debug, FromMeta)]
#[darling(derive_syn_parse)]
struct ContainerHashesArgs {
    #[darling(default)]
    bound: Option<LitStr>,
}

#[derive(Debug, FromMeta)]
#[darling(derive_syn_parse)]
struct FieldHashesArgs {
    #[darling(default)]
    unchecked: bool,
}

fn parse_hashes_bounds(attrs: &[Attribute]) -> syn::Result<Vec<WherePredicate>> {
    let mut wheres = Vec::new();
    for attr in attrs {
        if attr_str(attr).as_deref() == Some("hashes") {
            let ContainerHashesArgs { bound } = attr.parse_args()?;
            if let Some(bound) = bound {
                wheres.push(bound.parse()?);
            }
        }
    }
    Ok(wheres)
}

fn bounds_list_hashes(
    mut generics: Generics,
    data: &ObjectData,
    attrs: &[Attribute],
) -> syn::Result<Generics> {
    let wheres = parse_hashes_bounds(attrs)?;
    let g = &bounds_g(&generics);
    match data {
        ObjectData::Struct(data) => {
            'field: for f in data.fields.iter() {
                let ty = &f.ty;
                for attr in &f.attrs {
                    if attr_str(attr).as_deref() == Some("hashes") {
                        let FieldHashesArgs { unchecked, .. } = attr.parse_args()?;
                        if unchecked {
                            continue 'field;
                        }
                    }
                }
                if type_contains_generics(GContext { g, always: false }, ty) {
                    generics.make_where_clause().predicates.push(
                        parse_quote_spanned! { ty.span() =>
                            #ty: ::object_rainbow::ListHashes
                        },
                    );
                }
            }
        }
        ObjectData::Enum(data) => {
            for v in data.variants.iter() {
                'field: for f in v.fields.iter() {
                    let ty = &f.ty;
                    for attr in &f.attrs {
                        if attr_str(attr).as_deref() == Some("hashes") {
                            let FieldHashesArgs { unchecked, .. } = attr.parse_args()?;
                            if unchecked {
                                continue 'field;
                            }
                        }
                    }
                    if type_contains_generics(GContext { g, always: false }, ty) {
                        generics.make_where_clause().predicates.push(
                            parse_quote_spanned! { ty.span() =>
                                #ty: ::object_rainbow::ListHashes
                            },
                        );
                    }
                }
            }
        }
    }
    for bound in wheres {
        generics.make_where_clause().predicates.push(bound);
    }
    Ok(generics)
}

fn fields_list_hashes(fields: &syn::Fields) -> proc_macro2::TokenStream {
    match fields {
        syn::Fields::Named(fields) => {
            let let_self = fields.named.iter().map(|f| f.ident.as_ref().unwrap());
            let list_hashes = let_self.clone().zip(fields.named.iter()).map(|(i, f)| {
                quote_spanned! { f.ty.span() =>
                    #i.list_hashes(visitor)
                }
            });
            quote! {
                { #(#let_self),* } => {
                    #(#list_hashes);*
                }
            }
        }
        syn::Fields::Unnamed(fields) => {
            let let_self = fields
                .unnamed
                .iter()
                .enumerate()
                .map(|(i, f)| Ident::new(&format!("field{i}"), f.ty.span()));
            let list_hashes = let_self.clone().zip(fields.unnamed.iter()).map(|(i, f)| {
                quote_spanned! { f.ty.span() =>
                    #i.list_hashes(visitor)
                }
            });
            quote! {
                (#(#let_self),*) => {
                    #(#list_hashes);*
                }
            }
        }
        syn::Fields::Unit => quote! {
            { .. } => {}
        },
    }
}

fn gen_list_hashes(
    data: &ObjectData,
    attrs: &[Attribute],
) -> syn::Result<proc_macro2::TokenStream> {
    let untagged = parse_untagged(attrs)?;
    match data {
        ObjectData::Struct(data) => {
            let arm = fields_list_hashes(&data.fields);
            Ok(quote! {
                match self {
                    Self #arm
                }
            })
        }
        ObjectData::Enum(data) => {
            if data.variants.is_empty() {
                return Ok(quote! {});
            }
            let to_output = data.variants.iter().map(|v| {
                let ident = &v.ident;
                let arm = fields_list_hashes(&v.fields);
                quote! { Self::#ident #arm }
            });
            let tagged = if untagged.is_none() {
                quote! {
                    let kind = ::object_rainbow::Enum::kind(self);
                    let tag = ::object_rainbow::enumkind::EnumKind::to_tag(kind);
                    tag.list_hashes(visitor);
                }
            } else {
                quote! {}
            };
            Ok(quote! {
                #tagged;
                match self {
                    #(#to_output)*
                }
            })
        }
    }
}

/// ```rust
/// use object_rainbow::{ListHashes, Topological};
///
/// #[derive(ListHashes, Topological)]
/// struct Three<A, B, C> {
///     a: A,
///     b: B,
///     c: C,
/// }
///
/// object_rainbow::assert_impl!(
///     impl<A, B, C> Topological for Three<A, B, C>
///     where
///         A: Topological,
///         B: Topological,
///         C: Topological,
///     {}
/// );
/// ```
#[proc_macro_derive(Topological, attributes(topology))]
pub fn derive_topological(input: TokenStream) -> TokenStream {
    derive(input, |input| {
        let name = input.ident;
        let generics = input.generics.clone();
        let (_, ty_generics, _) = generics.split_for_impl();
        let generics = bounds_topological(
            input.generics,
            &(&input.data).try_into()?,
            &input.attrs,
            &name,
        )?;
        let traverse = gen_traverse(&(&input.data).try_into()?, &input.attrs)?;
        let (impl_generics, _, where_clause) = generics.split_for_impl();
        let target = parse_for(&name, &input.attrs);
        Ok(quote! {
            const _: () = {
                #[automatically_derived]
                impl #impl_generics ::object_rainbow::Topological for #target #ty_generics
                #where_clause
                {
                    fn traverse(
                        &self,
                        visitor: &mut (impl ?::core::marker::Sized + ::object_rainbow::PointVisitor),
                    ) {
                        #traverse
                    }
                }
            };
        })
    })
}

#[derive(Debug, FromMeta)]
#[darling(derive_syn_parse)]
struct ContainerTopologyArgs {
    #[darling(default)]
    recursive: bool,
    #[darling(default)]
    inline: bool,
    #[darling(default)]
    unchecked: bool,
    #[darling(default)]
    bound: Option<LitStr>,
}

fn parse_recursive_inline(
    attrs: &[Attribute],
) -> syn::Result<(bool, bool, bool, Vec<WherePredicate>)> {
    let mut r = false;
    let mut i = false;
    let mut u = false;
    let mut wheres = Vec::new();
    for attr in attrs {
        if attr_str(attr).as_deref() == Some("topology") {
            let ContainerTopologyArgs {
                recursive,
                inline,
                unchecked,
                bound,
            } = attr.parse_args()?;
            if recursive {
                r = true;
            }
            if inline {
                i = true;
            }
            if unchecked {
                u = true;
            }
            if let Some(bound) = bound {
                wheres.push(bound.parse()?);
            }
        }
    }
    Ok((r, i, u, wheres))
}

#[derive(Debug, FromMeta)]
#[darling(derive_syn_parse)]
struct FieldTopologyArgs {
    #[darling(default)]
    unchecked: bool,
    with: Option<Expr>,
}

fn bounds_topological(
    mut generics: Generics,
    data: &ObjectData,
    attrs: &[Attribute],
    name: &Ident,
) -> syn::Result<Generics> {
    let (recursive, inline, u, wheres) = parse_recursive_inline(attrs)?;
    let g = &bounds_g(&generics);
    let bound = if recursive {
        quote! { ::object_rainbow::Traversible }
    } else {
        quote! { ::object_rainbow::Topological }
    };
    match data {
        ObjectData::Struct(data) => {
            'field: for f in data.fields.iter() {
                let ty = &f.ty;
                for attr in &f.attrs {
                    if attr_str(attr).as_deref() == Some("topology") {
                        let FieldTopologyArgs { unchecked, .. } = attr.parse_args()?;
                        if unchecked {
                            continue 'field;
                        }
                    }
                }
                if u {
                    continue 'field;
                }
                if type_contains_generics(GContext { g, always: false }, ty) {
                    generics.make_where_clause().predicates.push(
                        parse_quote_spanned! { ty.span() =>
                            #ty: #bound
                        },
                    );
                }
            }
        }
        ObjectData::Enum(data) => {
            for v in data.variants.iter() {
                'field: for f in v.fields.iter() {
                    let ty = &f.ty;
                    for attr in &f.attrs {
                        if attr_str(attr).as_deref() == Some("topology") {
                            let FieldTopologyArgs { unchecked, .. } = attr.parse_args()?;
                            if unchecked {
                                continue 'field;
                            }
                        }
                    }
                    if u {
                        continue 'field;
                    }
                    if type_contains_generics(GContext { g, always: false }, ty) {
                        generics.make_where_clause().predicates.push(
                            parse_quote_spanned! { ty.span() =>
                                #ty: #bound
                            },
                        );
                    }
                }
            }
        }
    }
    let output_bound = if inline {
        quote! {
            ::object_rainbow::InlineOutput
        }
    } else {
        quote! {
            ::object_rainbow::ToOutput
        }
    };
    if recursive {
        generics
            .make_where_clause()
            .predicates
            .push(parse_quote_spanned! { name.span() =>
                Self: #output_bound
            });
    }
    for bound in wheres {
        generics.make_where_clause().predicates.push(bound);
    }
    Ok(generics)
}

fn fields_traverse(fields: &syn::Fields) -> proc_macro2::TokenStream {
    match fields {
        syn::Fields::Named(fields) => {
            let let_self = fields.named.iter().map(|f| f.ident.as_ref().unwrap());
            let traverse = let_self.clone().zip(fields.named.iter()).map(|(i, f)| {
                let mut w = None;
                for attr in &f.attrs {
                    if attr_str(attr).as_deref() == Some("topology") {
                        let FieldTopologyArgs { with, .. } = match attr.parse_args() {
                            Ok(args) => args,
                            Err(e) => return e.into_compile_error(),
                        };
                        if let Some(with) = with {
                            w = Some(with);
                        }
                    }
                }
                if let Some(with) = w {
                    quote_spanned! { f.ty.span() =>
                        #with(#i, visitor)
                    }
                } else {
                    quote_spanned! { f.ty.span() =>
                        #i.traverse(visitor)
                    }
                }
            });
            quote! {
                { #(#let_self),* } => {
                    #(#traverse);*
                }
            }
        }
        syn::Fields::Unnamed(fields) => {
            let let_self = fields
                .unnamed
                .iter()
                .enumerate()
                .map(|(i, f)| Ident::new(&format!("field{i}"), f.ty.span()));
            let traverse = let_self.clone().zip(fields.unnamed.iter()).map(|(i, f)| {
                let mut w = None;
                for attr in &f.attrs {
                    if attr_str(attr).as_deref() == Some("topology") {
                        let FieldTopologyArgs { with, .. } = match attr.parse_args() {
                            Ok(args) => args,
                            Err(e) => return e.into_compile_error(),
                        };
                        if let Some(with) = with {
                            w = Some(with);
                        }
                    }
                }
                if let Some(with) = w {
                    quote_spanned! { f.ty.span() =>
                        #with(#i, visitor)
                    }
                } else {
                    quote_spanned! { f.ty.span() =>
                        #i.traverse(visitor)
                    }
                }
            });
            quote! {
                (#(#let_self),*) => {
                    #(#traverse);*
                }
            }
        }
        syn::Fields::Unit => quote! {
            { .. } => {}
        },
    }
}

fn gen_traverse(data: &ObjectData, attrs: &[Attribute]) -> syn::Result<proc_macro2::TokenStream> {
    let untagged = parse_untagged(attrs)?;
    match data {
        ObjectData::Struct(data) => {
            let arm = fields_traverse(&data.fields);
            Ok(quote! {
                match self {
                    Self #arm
                }
            })
        }
        ObjectData::Enum(data) => {
            if data.variants.is_empty() {
                return Ok(quote! {});
            }
            let to_output = data.variants.iter().map(|v| {
                let ident = &v.ident;
                let arm = fields_traverse(&v.fields);
                quote! { Self::#ident #arm }
            });
            let tagged = if untagged.is_none() {
                quote! {
                    let kind = ::object_rainbow::Enum::kind(self);
                    let tag = ::object_rainbow::enumkind::EnumKind::to_tag(kind);
                    tag.traverse(visitor);
                }
            } else {
                quote! {}
            };
            Ok(quote! {
                #tagged;
                match self {
                    #(#to_output)*
                }
            })
        }
    }
}

/// ```rust
/// use object_rainbow::Size;
///
/// #[derive(Size)]
/// struct Three<A, B, C> {
///     a: A,
///     b: B,
///     c: C,
/// }
///
/// object_rainbow::assert_impl!(
///     impl<A, B, C> Size for Three<A, B, C>
///     where
///         A: Size<Size = typenum::U2>,
///         B: Size<Size = typenum::U3>,
///         C: Size<Size = typenum::U7>,
///     {}
/// );
///
/// assert_eq!(Three::<[u8; 2], [u8; 3], [u8; 7]>::SIZE, 12);
/// ```
#[proc_macro_derive(Size)]
pub fn derive_size(input: TokenStream) -> TokenStream {
    derive(input, |input| {
        let name = input.ident;
        let size_arr = gen_size_arr(&(&input.data).try_into()?)?;
        let size = gen_size(&(&input.data).try_into()?)?;
        let mut original_generics = input.generics.clone();
        let (generics, needs_output) = bounds_size(
            input.generics.clone(),
            &(&input.data).try_into()?,
            &size_arr,
        )?;
        let generics_array = generics.clone();
        let (_, _, where_clause_array) = generics_array.split_for_impl();
        original_generics
            .make_where_clause()
            .predicates
            .push(parse_quote!(
                Self: ::object_rainbow::SizeSumHelper<
                    SizeArray: ::object_rainbow::typenum::FoldAdd<
                        Output: ::object_rainbow::typenum::Unsigned
                    >
                >
            ));
        let (impl_generics, ty_generics, where_clause) = original_generics.split_for_impl();
        let mut generics = input.generics;
        if needs_output {
            generics.params.push(parse_quote!(
                __Output: ::object_rainbow::typenum::Unsigned
            ));
        }
        let (impl_generics_array, _, _) = generics.split_for_impl();
        let target = parse_for(&name, &input.attrs);
        Ok(quote! {
            const _: () = {
                use ::object_rainbow::typenum::tarr;

                #[automatically_derived]
                impl #impl_generics_array ::object_rainbow::SizeSumHelper
                for #target #ty_generics #where_clause_array {
                    const SIZE_ARRAY: usize = #size;
                    type SizeArray = #size_arr;
                }

                #[automatically_derived]
                impl #impl_generics ::object_rainbow::Size for #target #ty_generics #where_clause {
                    const SIZE: usize = <Self as ::object_rainbow::SizeSumHelper>::SIZE_ARRAY;
                    type Size = <
                        <Self as ::object_rainbow::SizeSumHelper>::SizeArray
                        as
                        ::object_rainbow::typenum::FoldAdd
                    >::Output;
                }
            };
        })
    })
}

fn bounds_size(
    mut generics: Generics,
    data: &ObjectData,
    size_arr: &proc_macro2::TokenStream,
) -> syn::Result<(Generics, bool)> {
    let g = &bounds_g(&generics);
    let is_enum = match data {
        ObjectData::Struct(data) => {
            for f in data.fields.iter() {
                let ty = &f.ty;
                if type_contains_generics(GContext { g, always: false }, ty) {
                    generics.make_where_clause().predicates.push(
                        parse_quote_spanned! { ty.span() =>
                            #ty: ::object_rainbow::Size
                        },
                    );
                }
            }
            if generics.params.is_empty() {
                generics.make_where_clause().predicates.push(parse_quote!(
                    #size_arr: ::object_rainbow::typenum::FoldAdd<
                        Output: ::object_rainbow::typenum::Unsigned
                    >
                ));
                false
            } else {
                generics.make_where_clause().predicates.push(parse_quote!(
                    #size_arr: ::object_rainbow::typenum::FoldAdd<
                        Output = __Output
                    >
                ));
                true
            }
        }
        ObjectData::Enum(data) => {
            for v in data.variants.iter() {
                for f in v.fields.iter() {
                    let ty = &f.ty;
                    if type_contains_generics(GContext { g, always: false }, ty) {
                        generics.make_where_clause().predicates.push(
                            parse_quote_spanned! { ty.span() =>
                                #ty: ::object_rainbow::Size
                            },
                        );
                    }
                }
            }
            for v in data.variants.iter().skip(1) {
                let arr = fields_size_arr(&v.fields, true);
                generics.make_where_clause().predicates.push(parse_quote!(
                    #arr: ::object_rainbow::typenum::FoldAdd<Output = __Output>
                ));
            }
            generics.make_where_clause().predicates.push(parse_quote!(
                #size_arr: ::object_rainbow::typenum::FoldAdd<Output = __Output>
            ));
            true
        }
    };
    Ok((generics, is_enum))
}

fn fields_size_arr(fields: &syn::Fields, as_enum: bool) -> proc_macro2::TokenStream {
    let kind_size = quote! {
        <
            <
                <
                    Self
                    as
                    ::object_rainbow::Enum
                >::Kind
                as
                ::object_rainbow::enumkind::EnumKind
            >::Tag
            as  ::object_rainbow::Size
        >::Size
    };
    if fields.is_empty() {
        return if as_enum {
            quote! { tarr![#kind_size, ::object_rainbow::typenum::consts::U0] }
        } else {
            quote! { tarr![::object_rainbow::typenum::consts::U0] }
        };
    }
    let size_arr = fields.iter().map(|f| {
        let ty = &f.ty;
        quote! { <#ty as ::object_rainbow::Size>::Size }
    });
    if as_enum {
        quote! { tarr![#kind_size, ::object_rainbow::typenum::consts::U0, #(#size_arr),*] }
    } else {
        quote! { tarr![::object_rainbow::typenum::consts::U0, #(#size_arr),*] }
    }
}

fn gen_size_arr(data: &ObjectData) -> syn::Result<proc_macro2::TokenStream> {
    match data {
        ObjectData::Struct(data) => Ok(fields_size_arr(&data.fields, false)),
        ObjectData::Enum(data) => {
            if let Some(v) = data.variants.first() {
                Ok(fields_size_arr(&v.fields, true))
            } else {
                Err(Error::new_spanned(
                    data.enum_token,
                    "empty `enum`s are not supported",
                ))
            }
        }
    }
}

fn fields_size(fields: &syn::Fields) -> proc_macro2::TokenStream {
    if fields.is_empty() {
        return quote! {0};
    }
    let size = fields.iter().map(|f| {
        let ty = &f.ty;
        quote! { <#ty as ::object_rainbow::Size>::SIZE }
    });
    quote! {
        #(#size)+*
    }
}

fn gen_size(data: &ObjectData) -> syn::Result<proc_macro2::TokenStream> {
    match data {
        ObjectData::Struct(data) => Ok(fields_size(&data.fields)),
        ObjectData::Enum(data) => {
            if let Some(v) = data.variants.first() {
                let size = fields_size(&v.fields);
                let kind_size = quote! {
                    <
                        <
                            <
                                Self
                                as
                                ::object_rainbow::Enum
                            >::Kind
                            as
                            ::object_rainbow::enumkind::EnumKind
                        >::Tag
                        as  ::object_rainbow::Size
                    >::SIZE
                };
                Ok(quote! { #kind_size + #size })
            } else {
                Err(Error::new_spanned(
                    data.enum_token,
                    "empty `enum`s are not supported",
                ))
            }
        }
    }
}

/// ```rust
/// use object_rainbow::{Parse, ParseInline, ParseInput};
///
/// #[derive(Parse)]
/// struct Three<A, B, C> {
///     a: A,
///     b: B,
///     c: C,
/// }
///
/// object_rainbow::assert_impl!(
///     impl<A, B, C, I> Parse<I> for Three<A, B, C>
///     where
///         A: ParseInline<I>,
///         B: ParseInline<I>,
///         C: Parse<I>,
///         I: ParseInput,
///     {}
/// );
/// ```
#[proc_macro_derive(Parse, attributes(parse))]
pub fn derive_parse(input: TokenStream) -> TokenStream {
    derive(input, |input| {
        let name = input.ident;
        let generics = input.generics.clone();
        let (_, ty_generics, _) = generics.split_for_impl();
        let (inp, generics) =
            bounds_parse(input.generics, &(&input.data).try_into()?, &input.attrs)?;
        let (parse, enum_parse) = gen_parse(&(&input.data).try_into()?, &input.attrs)?;
        let (impl_generics, _, where_clause) = generics.split_for_impl();
        let target = parse_for(&name, &input.attrs);
        let enum_parse = enum_parse.map(|enum_parse| {
            quote! {
                #[automatically_derived]
                impl #impl_generics ::object_rainbow::enumkind::EnumParse<#inp>
                for #target #ty_generics #where_clause
                {
                    fn enum_parse(
                        kind: <Self as ::object_rainbow::Enum>::Kind, mut input: #inp,
                    ) -> ::object_rainbow::Result<Self> {
                        #enum_parse
                    }
                }
            }
        });
        Ok(quote! {
            const _: () = {
                #[automatically_derived]
                impl #impl_generics ::object_rainbow::Parse<#inp> for #target #ty_generics
                #where_clause
                {
                    fn parse(mut input: #inp) -> ::object_rainbow::Result<Self> {
                        #parse
                    }
                }

                #enum_parse
            };
        })
    })
}

#[derive(Debug, FromMeta)]
#[darling(derive_syn_parse)]
struct ContainerParseArgs {
    #[darling(default)]
    unchecked: bool,
    #[darling(default)]
    bound: Option<LitStr>,
    #[darling(default)]
    generic: Option<LitStr>,
    #[darling(default)]
    input: Option<LitStr>,
}

fn parse_parse_args(
    attrs: &[Attribute],
) -> syn::Result<(bool, Ident, Vec<WherePredicate>, Vec<GenericParam>)> {
    let mut u = false;
    let mut inp = parse_quote!(__I);
    let mut wheres = Vec::new();
    let mut ig = Vec::new();
    for attr in attrs {
        if attr_str(attr).as_deref() == Some("parse") {
            let ContainerParseArgs {
                unchecked,
                input,
                bound,
                generic,
            } = attr.parse_args()?;
            if unchecked {
                u = true;
            }
            if let Some(input) = input {
                inp = input.parse()?;
            }
            if let Some(bound) = bound {
                wheres.push(bound.parse()?);
            }
            if let Some(generic) = generic {
                ig.push(generic.parse()?);
            }
        }
    }
    Ok((u, inp, wheres, ig))
}

#[derive(Debug, FromMeta)]
#[darling(derive_syn_parse)]
struct ParseArgs {
    #[darling(default)]
    unchecked: bool,
    with: Option<Expr>,
}

fn bounds_parse(
    mut generics: Generics,
    data: &ObjectData,
    attrs: &[Attribute],
) -> syn::Result<(Ident, Generics)> {
    let (recursive, _, _, _) = parse_recursive_inline(attrs)?;
    let (u, inp, wheres, ig) = parse_parse_args(attrs)?;
    let tr = |last| match (last, recursive) {
        (true, true) => {
            quote!(::object_rainbow::Parse<#inp> + ::object_rainbow::Object<#inp::Extra>)
        }
        (true, false) => quote!(::object_rainbow::Parse<#inp>),
        (false, true) => {
            quote!(::object_rainbow::ParseInline<#inp> + ::object_rainbow::Inline<#inp::Extra>)
        }
        (false, false) => quote!(::object_rainbow::ParseInline<#inp>),
    };
    match data {
        ObjectData::Struct(data) => {
            let last_at = data.fields.len().saturating_sub(1);
            'field: for (i, f) in data.fields.iter().enumerate() {
                let last = i == last_at;
                let ty = &f.ty;
                for attr in &f.attrs {
                    if attr_str(attr).as_deref() == Some("parse") {
                        let ParseArgs { unchecked, .. } = attr.parse_args::<ParseArgs>()?;
                        if unchecked {
                            continue 'field;
                        }
                    }
                }
                if u {
                    continue 'field;
                }
                let tr = tr(last);
                generics
                    .make_where_clause()
                    .predicates
                    .push(parse_quote_spanned! { ty.span() =>
                        #ty: #tr
                    });
            }
        }
        ObjectData::Enum(data) => {
            for v in data.variants.iter() {
                let last_at = v.fields.len().saturating_sub(1);
                'field: for (i, f) in v.fields.iter().enumerate() {
                    let ty = &f.ty;
                    for attr in &f.attrs {
                        if attr_str(attr).as_deref() == Some("parse") {
                            let ParseArgs { unchecked, .. } = attr.parse_args::<ParseArgs>()?;
                            if unchecked {
                                continue 'field;
                            }
                        }
                    }
                    if u {
                        continue 'field;
                    }
                    let last = i == last_at;
                    let tr = tr(last);
                    generics.make_where_clause().predicates.push(
                        parse_quote_spanned! { ty.span() =>
                            #ty: #tr
                        },
                    );
                }
            }
        }
    }
    generics.params.push(if recursive {
        parse_quote!(#inp: ::object_rainbow::PointInput<
            Extra: ::core::marker::Send + ::core::marker::Sync + ::core::clone::Clone
        >)
    } else {
        parse_quote!(#inp: ::object_rainbow::ParseInput)
    });
    for bound in wheres {
        generics.make_where_clause().predicates.push(bound);
    }
    generics.params.extend(ig);
    Ok((inp, generics))
}

fn gen_parse(
    data: &ObjectData,
    attrs: &[Attribute],
) -> syn::Result<(proc_macro2::TokenStream, Option<proc_macro2::TokenStream>)> {
    match parse_untagged(attrs)? {
        None => {}
        Some(untagged) => {
            return Err(syn::Error::new(
                untagged.span(),
                "`untagged` cannot be parsed",
            ));
        }
    };
    match data {
        ObjectData::Struct(data) => {
            let arm = fields_parse(&data.fields);
            Ok((quote! { Ok(Self #arm)}, None))
        }
        ObjectData::Enum(data) => {
            let parse = data.variants.iter().map(|v| {
                let ident = &v.ident;
                let arm = fields_parse(&v.fields);
                quote! {
                    <Self as ::object_rainbow::Enum>::Kind::#ident => Self::#ident #arm,
                }
            });
            Ok((
                quote! {
                    ::object_rainbow::enumkind::EnumParse::parse_as_enum(input)
                },
                Some(if data.variants.is_empty() {
                    quote! {
                        match kind {}
                    }
                } else {
                    quote! {
                        Ok(match kind {
                            #(#parse)*
                        })
                    }
                }),
            ))
        }
    }
}

fn fields_parse(fields: &syn::Fields) -> proc_macro2::TokenStream {
    let last_at = fields.len().saturating_sub(1);
    match fields {
        syn::Fields::Named(fields) => {
            let parse = fields.named.iter().enumerate().map(|(i, f)| {
                let last = i == last_at;
                let mut w = None;
                for attr in &f.attrs {
                    if attr_str(attr).as_deref() == Some("parse") {
                        let ParseArgs { with, .. } = match attr.parse_args::<ParseArgs>() {
                            Ok(args) => args,
                            Err(e) => return e.into_compile_error(),
                        };
                        if let Some(with) = with {
                            w = Some(with);
                        }
                    }
                }
                let i = f.ident.as_ref().unwrap();
                if let Some(with) = w {
                    let arg = if last {
                        quote!(input)
                    } else {
                        quote!(&mut input)
                    };
                    quote_spanned! { f.ty.span() =>
                        #i: #with(#arg)?
                    }
                } else {
                    let method = if last {
                        quote!(parse)
                    } else {
                        quote!(parse_inline)
                    };
                    quote_spanned! { f.ty.span() =>
                        #i: input.#method()?
                    }
                }
            });
            quote! { { #(#parse),* } }
        }
        syn::Fields::Unnamed(fields) => {
            let parse = fields.unnamed.iter().enumerate().map(|(i, f)| {
                let mut w = None;
                for attr in &f.attrs {
                    if attr_str(attr).as_deref() == Some("parse") {
                        let ParseArgs { with, .. } = match attr.parse_args::<ParseArgs>() {
                            Ok(args) => args,
                            Err(e) => return e.into_compile_error(),
                        };
                        if let Some(with) = with {
                            w = Some(with);
                        }
                    }
                }
                let last = i == last_at;
                if let Some(with) = w {
                    let arg = if last {
                        quote!(input)
                    } else {
                        quote!(&mut input)
                    };
                    quote_spanned! { f.ty.span() =>
                        #with(#arg)?
                    }
                } else {
                    let method = if last {
                        quote!(parse)
                    } else {
                        quote!(parse_inline)
                    };
                    quote_spanned! { f.ty.span() =>
                        input.#method()?
                    }
                }
            });
            quote! { (#(#parse),*) }
        }
        syn::Fields::Unit => quote! {},
    }
}

/// ```rust
/// use object_rainbow::{Parse, ParseInline, ParseInput};
///
/// #[derive(Parse, ParseInline)]
/// struct Three<A, B, C> {
///     a: A,
///     b: B,
///     c: C,
/// }
///
/// object_rainbow::assert_impl!(
///     impl<A, B, C, I> ParseInline<I> for Three<A, B, C>
///     where
///         A: ParseInline<I>,
///         B: ParseInline<I>,
///         C: ParseInline<I>,
///         I: ParseInput,
///     {}
/// );
/// ```
#[proc_macro_derive(ParseInline, attributes(parse))]
pub fn derive_parse_inline(input: TokenStream) -> TokenStream {
    derive(input, |input| {
        let name = input.ident;
        let generics = input.generics.clone();
        let (_, ty_generics, _) = generics.split_for_impl();
        let (inp, generics) =
            bounds_parse_inline(input.generics, &(&input.data).try_into()?, &input.attrs)?;
        let (parse_inline, enum_parse_inline) = gen_parse_inline(&(&input.data).try_into()?)?;
        let (impl_generics, _, where_clause) = generics.split_for_impl();
        let target = parse_for(&name, &input.attrs);
        let enum_parse_inline = enum_parse_inline.map(|enum_parse_inline| {
            quote! {
                #[automatically_derived]
                impl #impl_generics ::object_rainbow::enumkind::EnumParseInline<#inp>
                for #target #ty_generics #where_clause {
                    fn enum_parse_inline(
                        kind: <Self as ::object_rainbow::Enum>::Kind, input: &mut #inp,
                    ) -> ::object_rainbow::Result<Self> {
                        #enum_parse_inline
                    }
                }
            }
        });
        Ok(quote! {
            #[automatically_derived]
            impl #impl_generics ::object_rainbow::ParseInline<#inp>
            for #target #ty_generics #where_clause {
                fn parse_inline(input: &mut #inp) -> ::object_rainbow::Result<Self> {
                    #parse_inline
                }
            }

            #enum_parse_inline
        })
    })
}

fn bounds_parse_inline(
    mut generics: Generics,
    data: &ObjectData,
    attrs: &[Attribute],
) -> syn::Result<(Ident, Generics)> {
    let (recursive, _, _, _) = parse_recursive_inline(attrs)?;
    let (u, inp, wheres, ig) = parse_parse_args(attrs)?;
    let tr = if recursive {
        quote!(::object_rainbow::ParseInline<#inp> + ::object_rainbow::Inline<#inp::Extra>)
    } else {
        quote!(::object_rainbow::ParseInline<#inp>)
    };
    match data {
        ObjectData::Struct(data) => {
            'field: for f in data.fields.iter() {
                let ty = &f.ty;
                for attr in &f.attrs {
                    if attr_str(attr).as_deref() == Some("parse") {
                        let ParseArgs { unchecked, .. } = attr.parse_args::<ParseArgs>()?;
                        if unchecked {
                            continue 'field;
                        }
                    }
                }
                if u {
                    continue 'field;
                }
                generics
                    .make_where_clause()
                    .predicates
                    .push(parse_quote_spanned! { ty.span() =>
                        #ty: #tr
                    });
            }
        }
        ObjectData::Enum(data) => {
            for v in data.variants.iter() {
                'field: for f in v.fields.iter() {
                    let ty = &f.ty;
                    for attr in &f.attrs {
                        if attr_str(attr).as_deref() == Some("parse") {
                            let ParseArgs { unchecked, .. } = attr.parse_args::<ParseArgs>()?;
                            if unchecked {
                                continue 'field;
                            }
                        }
                    }
                    if u {
                        continue 'field;
                    }
                    generics.make_where_clause().predicates.push(
                        parse_quote_spanned! { ty.span() =>
                            #ty: #tr
                        },
                    );
                }
            }
        }
    }
    generics.params.push(if recursive {
        parse_quote!(#inp: ::object_rainbow::PointInput<
            Extra: ::core::marker::Send + ::core::marker::Sync
        >)
    } else {
        parse_quote!(#inp: ::object_rainbow::ParseInput)
    });
    for bound in wheres {
        generics.make_where_clause().predicates.push(bound);
    }
    for generic in ig {
        generics.params.push(parse_quote!(#generic));
    }
    Ok((inp, generics))
}

fn fields_parse_inline(fields: &syn::Fields) -> proc_macro2::TokenStream {
    match fields {
        syn::Fields::Named(fields) => {
            let parse = fields.named.iter().map(|f| {
                let i = f.ident.as_ref().unwrap();
                quote_spanned! { f.ty.span() =>
                    #i: input.parse_inline()?
                }
            });
            quote! { { #(#parse),* } }
        }
        syn::Fields::Unnamed(fields) => {
            let parse = fields.unnamed.iter().map(|f| {
                quote_spanned! { f.ty.span() =>
                    input.parse_inline()?
                }
            });
            quote! { (#(#parse),*) }
        }
        syn::Fields::Unit => quote! {},
    }
}

fn gen_parse_inline(
    data: &ObjectData,
) -> syn::Result<(proc_macro2::TokenStream, Option<proc_macro2::TokenStream>)> {
    match data {
        ObjectData::Struct(data) => {
            let arm = fields_parse_inline(&data.fields);
            Ok((quote! { Ok(Self #arm) }, None))
        }
        ObjectData::Enum(data) => {
            let parse_inline = data.variants.iter().map(|v| {
                let ident = &v.ident;
                let arm = fields_parse_inline(&v.fields);
                quote! {
                    <Self as ::object_rainbow::Enum>::Kind::#ident => Self::#ident #arm,
                }
            });
            Ok((
                quote! {
                    ::object_rainbow::enumkind::EnumParseInline::parse_as_inline_enum(input)
                },
                Some(if data.variants.is_empty() {
                    quote! {
                        match kind {}
                    }
                } else {
                    quote! {
                        Ok(match kind {
                            #(#parse_inline)*
                        })
                    }
                }),
            ))
        }
    }
}

/// ```rust
/// use object_rainbow::{Parse, ParseAsInline, ParseInline, ParseInput};
///
/// #[derive(ParseAsInline)]
/// struct Thing<T> {
///     inner: T,
/// }
///
/// object_rainbow::assert_impl!(
///     impl<T, I> Parse<I> for Thing<T>
///     where
///         Thing<T>: ParseInline<I>,
///         I: ParseInput,
///     {}
/// );
/// ```
#[proc_macro_derive(ParseAsInline)]
pub fn derive_parse_as_inline(input: TokenStream) -> TokenStream {
    derive(input, |input| {
        let name = input.ident;
        let generics = input.generics.clone();
        let (_, ty_generics, _) = generics.split_for_impl();
        let generics = bounds_parse_as_inline(input.generics, &name)?;
        let (impl_generics, _, where_clause) = generics.split_for_impl();
        let target = parse_for(&name, &input.attrs);
        Ok(quote! {
            #[automatically_derived]
            impl #impl_generics ::object_rainbow::Parse<__I> for #target #ty_generics
            #where_clause
            {
                fn parse(input: __I) -> ::object_rainbow::Result<Self> {
                    ::object_rainbow::ParseInline::<__I>::parse_as_inline(input)
                }
            }
        })
    })
}

fn bounds_parse_as_inline(mut generics: Generics, name: &Ident) -> syn::Result<Generics> {
    generics
        .make_where_clause()
        .predicates
        .push(parse_quote_spanned! { name.span() =>
            Self: ::object_rainbow::ParseInline::<__I>
        });
    generics
        .params
        .push(parse_quote!(__I: ::object_rainbow::ParseInput));
    Ok(generics)
}

fn parse_path(attr: &Attribute) -> syn::Result<Type> {
    attr.parse_args::<LitStr>()?.parse()
}

fn attr_str(attr: &Attribute) -> Option<String> {
    Some(attr.path().get_ident()?.to_string())
}

/// ```rust
/// use std::num::NonZero;
///
/// use object_rainbow::{Enum, MaybeHasNiche, ToOutput};
///
/// #[derive(Enum, ToOutput, MaybeHasNiche)]
/// enum WithDefault {
///     A(u8),
///     B(bool),
/// }
///
/// assert_eq!(Some(WithDefault::A(32)).vec(), [0, 32]);
/// assert_eq!(Some(WithDefault::B(true)).vec(), [1, 1]);
/// assert_eq!(None::<WithDefault>.vec(), [2, 0]);
///
/// #[derive(Enum, ToOutput, MaybeHasNiche)]
/// #[enumtag("NonZero<u8>")]
/// enum WithNz {
///     A(u8),
///     B(bool),
/// }
///
/// assert_eq!(None::<WithNz>.vec(), [0, 0]);
/// assert_eq!(Some(WithNz::A(32)).vec(), [1, 32]);
/// assert_eq!(Some(WithNz::B(true)).vec(), [2, 1]);
///
/// #[derive(Enum, ToOutput, MaybeHasNiche)]
/// #[enumtag("bool")]
/// enum WithBool {
///     A(u8),
///     B(bool),
/// }
///
/// assert_eq!(Some(WithBool::A(32)).vec(), [0, 32]);
/// assert_eq!(Some(WithBool::B(true)).vec(), [1, 1]);
/// assert_eq!(None::<WithBool>.vec(), [2, 0]);
///
/// #[derive(Enum, ToOutput, MaybeHasNiche)]
/// #[enumtag("u8")]
/// enum WithU8 {
///     A(u8),
///     B(bool),
/// }
///
/// assert_eq!(Some(WithU8::A(32)).vec(), [0, 32]);
/// assert_eq!(Some(WithU8::B(true)).vec(), [1, 1]);
/// assert_eq!(None::<WithU8>.vec(), [1, 2]);
///
/// #[derive(Enum, ToOutput, MaybeHasNiche)]
/// #[enumtag("u8")]
/// enum WithoutNiche {
///     A(u8),
///     B(u8),
/// }
///
/// assert_eq!(Some(WithoutNiche::A(32)).vec(), [255, 0, 32]);
/// assert_eq!(Some(WithoutNiche::B(1)).vec(), [255, 1, 1]);
/// assert_eq!(None::<WithoutNiche>.vec(), [254]);
///
/// #[derive(Enum, ToOutput, MaybeHasNiche)]
/// #[enumtag("bool")]
/// #[niche(tag)]
/// enum WithBoolTag {
///     A(u8),
///     B(bool),
/// }
///
/// assert_eq!(Some(WithBoolTag::A(32)).vec(), [0, 32]);
/// assert_eq!(Some(WithBoolTag::B(true)).vec(), [1, 1]);
/// assert_eq!(None::<WithBoolTag>.vec(), [2]);
///
/// #[derive(Enum, ToOutput, MaybeHasNiche)]
/// #[enumtag("char")]
/// #[niche(tag)]
/// enum WithChar {
///     A(u8),
///     B(bool),
/// }
///
/// assert_eq!(Some(WithChar::A(32)).vec(), [0, 32]);
/// assert_eq!(Some(WithChar::B(true)).vec(), [1, 1]);
/// assert_eq!(None::<WithChar>.vec(), [255]);
/// ```
#[proc_macro_derive(Enum, attributes(enumtag))]
pub fn derive_enum(input: TokenStream) -> TokenStream {
    derive(input, |input| {
        let name = input.ident;
        let generics = input.generics.clone();
        let (_, ty_generics, _) = generics.split_for_impl();
        let generics = input.generics;
        let length = gen_length(&(&input.data).try_into()?)?;
        let variants = gen_variants(&(&input.data).try_into()?)?;
        let variant_count = gen_variant_count(&(&input.data).try_into()?)?;
        let to_tag = gen_to_tag(&(&input.data).try_into()?)?;
        let from_tag = gen_from_tag(&(&input.data).try_into()?)?;
        let kind = gen_kind(&(&input.data).try_into()?)?;
        let (impl_generics, _, where_clause) = generics.split_for_impl();
        let mut errors = Vec::new();
        let mut enumtag = None;
        for attr in &input.attrs {
            if attr_str(attr).as_deref() == Some("enumtag") {
                match parse_path(attr) {
                    Ok(path) => {
                        if enumtag.is_some() {
                            errors.push(Error::new_spanned(path, "duplicate tag"));
                        } else {
                            enumtag = Some(path);
                        }
                    }
                    Err(e) => errors.push(e),
                }
            }
        }
        let enumtag = enumtag.unwrap_or_else(|| {
            parse_quote!(
                ::object_rainbow::partial_byte_tag::PartialByteTag<#length>
            )
        });
        let errors = errors.into_iter().map(|e| e.into_compile_error());
        let target = parse_for(&name, &input.attrs);
        Ok(quote! {
            const _: () = {
                #(#errors)*

                use ::object_rainbow::enumkind::EnumKind;

                #[derive(
                    ::core::clone::Clone,
                    ::core::marker::Copy,
                    ::object_rainbow::ParseAsInline,
                )]
                pub enum __Kind {
                    #variants
                }

                #[automatically_derived]
                impl ::object_rainbow::enumkind::EnumKind for __Kind {
                    type Tag = ::object_rainbow::enumkind::EnumTag<
                        #enumtag,
                        #variant_count,
                    >;

                    fn to_tag(self) -> Self::Tag {
                        #to_tag
                    }

                    fn from_tag(tag: Self::Tag) -> Self {
                        #from_tag
                    }
                }

                impl<I: ::object_rainbow::ParseInput> ::object_rainbow::ParseInline<I> for __Kind {
                    fn parse_inline(input: &mut I) -> ::object_rainbow::Result<Self> {
                        Ok(::object_rainbow::enumkind::EnumKind::from_tag(input.parse_inline()?))
                    }
                }

                impl ::object_rainbow::MaybeHasNiche for __Kind {
                    type MnArray = <#enumtag as ::object_rainbow::MaybeHasNiche>::MnArray;
                }

                #[automatically_derived]
                impl #impl_generics ::object_rainbow::Enum for #target #ty_generics #where_clause {
                    type Kind = __Kind;

                    fn kind(&self) -> Self::Kind {
                        #kind
                    }
                }
            };
        })
    })
}

fn gen_length(data: &ObjectData) -> syn::Result<proc_macro2::TokenStream> {
    match data {
        ObjectData::Struct(data) => Err(Error::new_spanned(
            data.struct_token,
            "`struct`s are not supported",
        )),
        ObjectData::Enum(data) => {
            let name = format!("U{}", data.variants.len());
            let ident = Ident::new(&name, data.variants.span());
            Ok(quote! { ::object_rainbow::typenum::#ident })
        }
    }
}

fn gen_variants(data: &ObjectData) -> syn::Result<proc_macro2::TokenStream> {
    match data {
        ObjectData::Struct(data) => Err(Error::new_spanned(
            data.struct_token,
            "`struct`s are not supported",
        )),
        ObjectData::Enum(data) => {
            let variants = data.variants.iter().map(|v| &v.ident);
            Ok(quote! { #(#variants),* })
        }
    }
}

fn gen_variant_count(data: &ObjectData) -> syn::Result<proc_macro2::TokenStream> {
    match data {
        ObjectData::Struct(data) => Err(Error::new_spanned(
            data.struct_token,
            "`struct`s are not supported",
        )),
        ObjectData::Enum(data) => {
            let variant_count = data.variants.len();
            Ok(quote! { #variant_count })
        }
    }
}

fn gen_to_tag(data: &ObjectData) -> syn::Result<proc_macro2::TokenStream> {
    match data {
        ObjectData::Struct(data) => Err(Error::new_spanned(
            data.struct_token,
            "`struct`s are not supported",
        )),
        ObjectData::Enum(data) => {
            let to_tag = data.variants.iter().enumerate().map(|(i, v)| {
                let ident = &v.ident;
                quote_spanned! { ident.span() =>
                    Self::#ident => ::object_rainbow::enumkind::EnumTag::from_const::<#i>(),
                }
            });
            Ok(quote! {
                match self {
                    #(#to_tag)*
                }
            })
        }
    }
}

fn gen_from_tag(data: &ObjectData) -> syn::Result<proc_macro2::TokenStream> {
    match data {
        ObjectData::Struct(data) => Err(Error::new_spanned(
            data.struct_token,
            "`struct`s are not supported",
        )),
        ObjectData::Enum(data) => {
            let from_tag = data.variants.iter().enumerate().map(|(i, v)| {
                let ident = &v.ident;
                quote_spanned! { ident.span() =>
                    #i => Self::#ident,
                }
            });
            Ok(quote! {
                match tag.to_usize() {
                    #(#from_tag)*
                    _ => unreachable!(),
                }
            })
        }
    }
}

fn gen_kind(data: &ObjectData) -> syn::Result<proc_macro2::TokenStream> {
    match data {
        ObjectData::Struct(data) => Err(Error::new_spanned(
            data.struct_token,
            "`struct`s are not supported",
        )),
        ObjectData::Enum(data) => {
            if data.variants.is_empty() {
                return Ok(quote! {
                    match *self {}
                });
            }
            let variants = data.variants.iter().map(|v| {
                let ident = &v.ident;
                quote_spanned! { ident.span() =>
                    Self::#ident { .. } => __Kind::#ident,
                }
            });
            Ok(quote! {
                match self {
                    #(#variants)*
                }
            })
        }
    }
}

/// ```rust
/// use object_rainbow::{MaybeHasNiche, Size};
///
/// #[derive(Size, MaybeHasNiche)]
/// struct WithHole(bool, u8);
///
/// #[derive(Size, MaybeHasNiche)]
/// struct NoHole(u8, u8);
///
/// assert_eq!(Option::<WithHole>::SIZE, 2);
/// assert_eq!(Option::<(object_rainbow::ff::Ff, NoHole)>::SIZE, 3);
/// ```
#[proc_macro_derive(MaybeHasNiche, attributes(niche))]
pub fn derive_maybe_has_niche(input: TokenStream) -> TokenStream {
    derive(input, |input| {
        let name = input.ident;
        let mn_array = gen_mn_array(&(&input.data).try_into()?, &input.attrs)?;
        let (_, ty_generics, _) = input.generics.split_for_impl();
        let generics = bounds_maybe_has_niche(
            input.generics.clone(),
            &(&input.data).try_into()?,
            &input.attrs,
        )?;
        let (impl_generics, _, where_clause) = generics.split_for_impl();
        let target = parse_for(&name, &input.attrs);
        Ok(quote! {
            const _: () = {
                use ::object_rainbow::typenum::tarr;

                #[automatically_derived]
                impl #impl_generics ::object_rainbow::MaybeHasNiche
                for #target #ty_generics #where_clause {
                    type MnArray = #mn_array;
                }
            };
        })
    })
}

#[derive(Debug, FromMeta)]
#[darling(derive_syn_parse)]
struct ContainerNicheArgs {
    #[darling(default)]
    tag: bool,
}

fn parse_niche_tag(attrs: &[Attribute]) -> syn::Result<bool> {
    let mut t = false;
    for attr in attrs {
        if attr_str(attr).as_deref() == Some("niche") {
            let ContainerNicheArgs { tag } = attr.parse_args()?;
            if tag {
                t = true;
            }
        }
    }
    Ok(t)
}

fn bounds_maybe_has_niche(
    mut generics: Generics,
    data: &ObjectData,
    attrs: &[Attribute],
) -> syn::Result<Generics> {
    let tag = parse_niche_tag(attrs)?;
    match data {
        ObjectData::Struct(data) => {
            for f in data.fields.iter() {
                let ty = &f.ty;
                generics
                    .make_where_clause()
                    .predicates
                    .push(parse_quote_spanned! { ty.span() =>
                        #ty: ::object_rainbow::MaybeHasNiche<
                            MnArray: ::object_rainbow::MnArray<
                                MaybeNiche: ::object_rainbow::MaybeNiche
                            >
                        >
                    });
            }
        }
        ObjectData::Enum(data) => {
            if tag {
                return Ok(generics);
            }
            generics.params.push(parse_quote!(
                __N: ::object_rainbow::typenum::Unsigned
            ));
            for (i, v) in data.variants.iter().enumerate() {
                let mn_array = fields_mn_array(&v.fields, Some(i));
                generics
                    .make_where_clause()
                    .predicates
                    .push(parse_quote_spanned! { v.span() =>
                        #mn_array: ::object_rainbow::MnArray<
                            MaybeNiche: ::object_rainbow::NicheOr<N = __N>
                        >
                    });
                for f in v.fields.iter() {
                    let ty = &f.ty;
                    generics.make_where_clause().predicates.push(
                        parse_quote_spanned! { ty.span() =>
                            #ty: ::object_rainbow::MaybeHasNiche<
                                MnArray: ::object_rainbow::MnArray<
                                    MaybeNiche: ::object_rainbow::MaybeNiche
                                >
                            >
                        },
                    );
                }
            }
        }
    }
    Ok(generics)
}

fn fields_mn_array(fields: &syn::Fields, variant: Option<usize>) -> proc_macro2::TokenStream {
    let mn_array = fields.iter().map(|f| {
        let ty = &f.ty;
        quote! {
            <
                <
                    #ty
                    as
                    ::object_rainbow::MaybeHasNiche
                >::MnArray
                as
                ::object_rainbow::MnArray
            >::MaybeNiche
        }
    });
    if let Some(variant) = variant {
        let kind_niche = quote! {
            ::object_rainbow::AutoEnumNiche<Self, #variant>
        };
        quote! {
            tarr![
                #kind_niche,
                ::object_rainbow::NoNiche<::object_rainbow::HackNiche<#variant>>, #(#mn_array),*
            ]
        }
    } else {
        quote! { tarr![#(#mn_array),*] }
    }
}

fn gen_mn_array(data: &ObjectData, attrs: &[Attribute]) -> syn::Result<proc_macro2::TokenStream> {
    let tag = parse_niche_tag(attrs)?;
    match data {
        ObjectData::Struct(data) => Ok(fields_mn_array(&data.fields, None)),
        ObjectData::Enum(data) => {
            if tag {
                return Ok(quote! {
                    <
                        <Self as ::object_rainbow::Enum>::Kind as ::object_rainbow::MaybeHasNiche
                    >::MnArray
                });
            }
            let mn_array = data.variants.iter().enumerate().map(|(i, v)| {
                let mn_array = fields_mn_array(&v.fields, Some(i));
                quote! { <#mn_array as ::object_rainbow::MnArray>::MaybeNiche }
            });
            Ok(quote! {
                ::object_rainbow::NicheFoldOrArray<tarr![#(#mn_array),*]>
            })
        }
    }
}

#[proc_macro_derive(CanonicalExtra)]
pub fn derive_canonical_extra(input: TokenStream) -> TokenStream {
    derive(input, |input| {
        let name = input.ident;
        let generics = input.generics.clone();
        let (_, ty_generics, _) = generics.split_for_impl();
        let generics = bounds_canonical_extra(input.generics, &(&input.data).try_into()?)?;
        let (impl_generics, _, where_clause) = generics.split_for_impl();
        let target = parse_for(&name, &input.attrs);
        Ok(quote! {
            #[automatically_derived]
            impl #impl_generics ::object_rainbow::CanonicalExtra for #target #ty_generics
            #where_clause
            {
                type Extra = __Extra;
            }
        })
    })
}

fn bounds_canonical_extra(mut generics: Generics, data: &ObjectData) -> syn::Result<Generics> {
    match data {
        ObjectData::Struct(data) => {
            if let Some(f) = data.fields.iter().next() {
                let ty = &f.ty;
                generics
                    .make_where_clause()
                    .predicates
                    .push(parse_quote_spanned! { ty.span() =>
                        #ty: ::object_rainbow::CanonicalExtra<Extra = __Extra>
                    });
            }
        }
        ObjectData::Enum(data) => {
            for variant in &data.variants {
                if let Some(f) = variant.fields.iter().next() {
                    let ty = &f.ty;
                    generics.make_where_clause().predicates.push(
                        parse_quote_spanned! { ty.span() =>
                            #ty: ::object_rainbow::CanonicalExtra<Extra = __Extra>
                        },
                    );
                }
            }
        }
    }
    generics.params.push(parse_quote!(__Extra));
    Ok(generics)
}

#[proc_macro_derive(ToCanonicalExtra)]
pub fn derive_to_canonical_extra(input: TokenStream) -> TokenStream {
    derive(input, |input| {
        let name = input.ident;
        let generics = input.generics.clone();
        let (_, ty_generics, _) = generics.split_for_impl();
        let generics = bounds_to_canonical_extra(input.generics, &(&input.data).try_into()?)?;
        let canonical_extra = gen_canonical_extra(&(&input.data).try_into()?)?;
        let (impl_generics, _, where_clause) = generics.split_for_impl();
        let target = parse_for(&name, &input.attrs);
        Ok(quote! {
            #[automatically_derived]
            impl #impl_generics ::object_rainbow::ToCanonicalExtra for #target #ty_generics
            #where_clause
            {
                fn canonical_extra(&self) -> Self::Extra {
                    #canonical_extra
                }
            }
        })
    })
}

fn bounds_to_canonical_extra(mut generics: Generics, data: &ObjectData) -> syn::Result<Generics> {
    match data {
        ObjectData::Struct(data) => {
            if let Some(f) = data.fields.iter().next() {
                let ty = &f.ty;
                generics
                    .make_where_clause()
                    .predicates
                    .push(parse_quote_spanned! { ty.span() =>
                        #ty: ::object_rainbow::ToCanonicalExtra<Extra = __Extra>
                    });
            }
        }
        ObjectData::Enum(data) => {
            for variant in &data.variants {
                if let Some(f) = variant.fields.iter().next() {
                    let ty = &f.ty;
                    generics.make_where_clause().predicates.push(
                        parse_quote_spanned! { ty.span() =>
                            #ty: ::object_rainbow::ToCanonicalExtra<Extra = __Extra>
                        },
                    );
                }
            }
        }
    }
    generics.params.push(parse_quote!(__Extra));
    Ok(generics)
}

fn fields_canonical_extra(
    fields: &syn::Fields,
    unit_span: Option<Span>,
) -> proc_macro2::TokenStream {
    match fields {
        syn::Fields::Named(fields) => {
            if let Some(f) = fields.named.iter().next() {
                let ident = f.ident.as_ref().unwrap();
                quote! {
                    { #ident, .. }
                        => ::object_rainbow::ToCanonicalExtra::canonical_extra(#ident),
                }
            } else {
                let span = fields.brace_token.span.close();
                syn::Error::new(span, "no fields").into_compile_error()
            }
        }
        syn::Fields::Unnamed(fields) => {
            if !fields.unnamed.is_empty() {
                quote! {
                    (__first, ..)
                        => ::object_rainbow::ToCanonicalExtra::canonical_extra(__first),
                }
            } else {
                let span = fields.paren_token.span.close();
                syn::Error::new(span, "no fields").into_compile_error()
            }
        }
        syn::Fields::Unit => syn::Error::new(unit_span.unwrap(), "no fields").into_compile_error(),
    }
}

fn gen_canonical_extra(data: &ObjectData) -> syn::Result<proc_macro2::TokenStream> {
    match data {
        ObjectData::Struct(data) => {
            let arm = fields_canonical_extra(&data.fields, data.semi_token.map(|x| x.span));
            Ok(quote! {
                match self {
                    Self #arm
                }
            })
        }
        ObjectData::Enum(data) => {
            let arms = data.variants.iter().map(|variant| {
                let ident = &variant.ident;
                let arm = fields_canonical_extra(&variant.fields, Some(ident.span()));
                quote! {
                    Self::#ident #arm
                }
            });
            Ok(quote! {
                match self {
                    #(#arms)*
                }
            })
        }
    }
}

#[derive(FromDeriveInput)]
struct Simple {
    ident: Ident,
    generics: Generics,
    data: ObjectData,
}

fn destruct_fields(fields: &syn::Fields, names: &[Ident]) -> proc_macro2::TokenStream {
    match fields {
        syn::Fields::Named(_) => {
            quote! { { #(#names),* } }
        }
        syn::Fields::Unnamed(_) => {
            quote! { (#(#names),*) }
        }
        syn::Fields::Unit => quote! { { .. } },
    }
}

fn construct_fields(fields: &syn::Fields, names: &[Ident]) -> proc_macro2::TokenStream {
    match fields {
        syn::Fields::Named(_) => {
            quote! { { #(#names),* } }
        }
        syn::Fields::Unnamed(_) => {
            quote! { (#(#names),*) }
        }
        syn::Fields::Unit => quote! {},
    }
}

fn destruct_fields_prefix(
    fields: &syn::Fields,
    names: &[Ident],
    prefix: &str,
) -> proc_macro2::TokenStream {
    match fields {
        syn::Fields::Named(_) => {
            let names = names.iter().map(|ident| {
                let var = Ident::new(&format!("{prefix}{ident}"), ident.span());
                quote! { #ident: #var }
            });
            quote! { { #(#names),* } }
        }
        syn::Fields::Unnamed(_) => {
            let names = names
                .iter()
                .map(|ident| Ident::new(&format!("{prefix}{ident}"), ident.span()));
            quote! { (#(#names),*) }
        }
        syn::Fields::Unit => quote! { { .. } },
    }
}

fn field_names(fields: &syn::Fields) -> Vec<Ident> {
    match fields {
        syn::Fields::Named(fields) => fields
            .named
            .iter()
            .map(|f| f.ident.clone().unwrap())
            .collect(),
        syn::Fields::Unnamed(fields) => fields
            .unnamed
            .iter()
            .enumerate()
            .map(|(i, f)| Ident::new(&format!("field{i}"), f.ty.span()))
            .collect(),
        syn::Fields::Unit => Vec::new(),
    }
}

fn fields_bounds(
    generics: &mut Generics,
    fields: &syn::Fields,
    g: &BTreeSet<Ident>,
    tr: &proc_macro2::TokenStream,
    when: &impl Fn(usize, &syn::Field) -> bool,
) {
    for (ix, field) in fields.iter().enumerate() {
        let ty = &field.ty;
        if when(ix, field) && type_contains_generics(GContext { g, always: false }, ty) {
            generics
                .make_where_clause()
                .predicates
                .push(parse_quote_spanned! { ty.span() =>
                    #ty: #tr
                });
        }
    }
}

fn data_bounds(
    generics: &mut Generics,
    data: &ObjectData,
    g: &BTreeSet<Ident>,
    tr: &proc_macro2::TokenStream,
    when: &impl Fn(usize, &syn::Field) -> bool,
) {
    match data {
        ObjectData::Struct(data) => fields_bounds(generics, &data.fields, g, tr, when),
        ObjectData::Enum(data) => {
            for variant in &data.variants {
                fields_bounds(generics, &variant.fields, g, tr, when);
            }
        }
    }
}

fn simple_bounds(
    generics: &mut Generics,
    data: &ObjectData,
    g: &BTreeSet<Ident>,
    tr: &proc_macro2::TokenStream,
) {
    data_bounds(generics, data, g, tr, &|_, _| true);
}

#[proc_macro_derive(XClone)]
pub fn derive_xclone(input: TokenStream) -> TokenStream {
    derive(input, |input| {
        let Simple {
            ident,
            mut generics,
            data,
        } = Simple::from_derive_input(&input)?;
        let g = bounds_g(&generics);
        simple_bounds(&mut generics, &data, &g, &quote! { ::core::clone::Clone });
        let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();
        let for_fields = |variant, fields| {
            let names = field_names(fields);
            let destruct = destruct_fields(fields, &names);
            let construct = construct_fields(fields, &names);
            let clone = names.iter().map(|ident| {
                quote! {
                    let #ident = ::core::clone::Clone::clone(#ident);
                }
            });
            quote! { #variant #destruct => { #(#clone)* #variant #construct } }
        };
        let clone = match data {
            ObjectData::Struct(data) => for_fields(quote! { Self }, &data.fields),
            ObjectData::Enum(data) => {
                let v = data.variants.iter().map(|variant| {
                    let vn = &variant.ident;
                    for_fields(quote! { #ident::#vn }, &variant.fields)
                });
                quote! { #(#v)* }
            }
        };
        Ok(quote! {
            #[automatically_derived]
            impl #impl_generics ::core::clone::Clone for #ident #ty_generics #where_clause {
                #[allow(clippy::diverging_sub_expression)]
                fn clone(&self) -> Self {
                    match self {
                        #clone
                    }
                }
            }
        })
    })
}

#[proc_macro_derive(XCopy)]
pub fn derive_xcopy(input: TokenStream) -> TokenStream {
    derive(input, |input| {
        let Simple {
            ident,
            mut generics,
            data,
        } = Simple::from_derive_input(&input)?;
        let g = bounds_g(&generics);
        simple_bounds(&mut generics, &data, &g, &quote! { ::core::marker::Copy });
        let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();
        Ok(quote! {
            #[automatically_derived]
            impl #impl_generics ::core::marker::Copy for #ident #ty_generics #where_clause {}
        })
    })
}

#[proc_macro_derive(XPartialEq)]
pub fn derive_xpartial_eq(input: TokenStream) -> TokenStream {
    derive(input, |input| {
        let Simple {
            ident,
            mut generics,
            data,
        } = Simple::from_derive_input(&input)?;
        let g = bounds_g(&generics);
        simple_bounds(&mut generics, &data, &g, &quote! { ::core::cmp::PartialEq });
        let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();
        let for_fields = |variant, fields| {
            let names = field_names(fields);
            let destruct_self = destruct_fields_prefix(fields, &names, "__self_");
            let destruct_other = destruct_fields_prefix(fields, &names, "__other_");
            let eq = if names.is_empty() {
                quote! { true }
            } else {
                let eq = names.iter().map(|ident| {
                    let ident_self = Ident::new(&format!("__self_{ident}"), ident.span());
                    let ident_other = Ident::new(&format!("__other_{ident}"), ident.span());
                    quote! {
                        #ident_self == #ident_other
                    }
                });
                quote! { #(#eq)&&* }
            };
            quote! { (#variant #destruct_self, #variant #destruct_other) => #eq, }
        };
        let clone = match data {
            ObjectData::Struct(data) => for_fields(quote! { Self }, &data.fields),
            ObjectData::Enum(data) => {
                let v = data.variants.iter().map(|variant| {
                    let vn = &variant.ident;
                    for_fields(quote! { #ident::#vn }, &variant.fields)
                });
                quote! {
                    #(#v)*
                    _ => false,
                }
            }
        };
        Ok(quote! {
            #[automatically_derived]
            impl #impl_generics ::core::cmp::PartialEq for #ident #ty_generics #where_clause {
                #[allow(clippy::diverging_sub_expression)]
                #[allow(nonstandard_style)]
                fn eq(&self, __other: &Self) -> bool {
                    match (self, __other) {
                        #clone
                    }
                }
            }
        })
    })
}

#[proc_macro_derive(XEq)]
pub fn derive_xeq(input: TokenStream) -> TokenStream {
    derive(input, |input| {
        let Simple {
            ident,
            mut generics,
            data,
        } = Simple::from_derive_input(&input)?;
        let g = bounds_g(&generics);
        simple_bounds(&mut generics, &data, &g, &quote! { ::core::cmp::Eq });
        let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();
        Ok(quote! {
            #[automatically_derived]
            impl #impl_generics ::core::cmp::Eq for #ident #ty_generics #where_clause {}
        })
    })
}

#[proc_macro_derive(FetchBytes)]
pub fn derive_fetch_bytes(input: TokenStream) -> TokenStream {
    derive(input, |input| {
        let Simple {
            ident,
            mut generics,
            data,
        } = Simple::from_derive_input(&input)?;
        let g = bounds_g(&generics);
        data_bounds(
            &mut generics,
            &data,
            &g,
            &quote! { ::object_rainbow::FetchBytes },
            &|ix, f| match f.ident.as_ref() {
                Some(ident) => ident == "fetch",
                None => ix == 0,
            },
        );
        let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();
        let for_fields = |variant: proc_macro2::TokenStream,
                          fields: &syn::Fields,
                          tail: &proc_macro2::TokenStream| {
            Ok(match fields {
                syn::Fields::Named(_) => quote! {
                    #variant { fetch, .. } => ::object_rainbow::FetchBytes::#tail,
                },
                syn::Fields::Unnamed(_) => quote! {
                    #variant(fetch, ..) => ::object_rainbow::FetchBytes::#tail,
                },
                syn::Fields::Unit => {
                    return Err(syn::Error::new(variant.span(), "nothing to fetch from"));
                }
            })
        };
        let call = |tail| match &data {
            ObjectData::Struct(data) => for_fields(quote! { Self }, &data.fields, &tail),
            ObjectData::Enum(data) => {
                let v = data
                    .variants
                    .iter()
                    .map(|variant| {
                        let vn = &variant.ident;
                        for_fields(quote! { #ident::#vn }, &variant.fields, &tail)
                    })
                    .collect::<syn::Result<Vec<_>>>()?;
                Ok(quote! { #(#v)* })
            }
        };
        let fetch_bytes = call(quote! { fetch_bytes(fetch) })?;
        let fetch_data = call(quote! { fetch_data(fetch) })?;
        let fetch_bytes_local = call(quote! { fetch_bytes_local(fetch) })?;
        let fetch_data_local = call(quote! { fetch_data_local(fetch) })?;
        let as_inner = call(quote! { as_inner(fetch) })?;
        let as_resolve = call(quote! { as_resolve(fetch) })?;
        let try_unwrap_resolve = call(quote! {
            try_unwrap_resolve(::std::sync::Arc::new(fetch))
        })?;
        Ok(quote! {
            #[automatically_derived]
            impl #impl_generics ::object_rainbow::FetchBytes for #ident #ty_generics #where_clause {
                fn fetch_bytes(&'_ self) -> ::object_rainbow::FailFuture<
                    '_,
                    ::object_rainbow::ByteNode,
                > {
                    match self {
                        #fetch_bytes
                    }
                }

                fn fetch_data(&'_ self) -> ::object_rainbow::FailFuture<
                    '_,
                    ::std::vec::Vec<u8>,
                > {
                    match self {
                        #fetch_data
                    }
                }

                fn fetch_bytes_local(&self) -> ::object_rainbow::Result<
                    ::core::option::Option<::object_rainbow::ByteNode>,
                > {
                    match self {
                        #fetch_bytes_local
                    }
                }

                fn fetch_data_local(&self) -> ::core::option::Option<::std::vec::Vec<u8>> {
                    match self {
                        #fetch_data_local
                    }
                }

                fn as_inner(&self) -> ::core::option::Option<&dyn ::core::any::Any> {
                    match self {
                        #as_inner
                    }
                }

                fn as_resolve(&self) -> ::core::option::Option<
                    &::std::sync::Arc<dyn ::object_rainbow::Resolve>
                > {
                    match self {
                        #as_resolve
                    }
                }

                fn try_unwrap_resolve(
                    self: ::std::sync::Arc<Self>,
                ) -> ::core::option::Option<::std::sync::Arc<dyn ::object_rainbow::Resolve>> {
                    match ::std::sync::Arc::try_unwrap(self).ok()? {
                        #try_unwrap_resolve
                    }
                }
            }
        })
    })
}

#[proc_macro_derive(Singular)]
pub fn derive_singular(input: TokenStream) -> TokenStream {
    derive(input, |input| {
        let Simple {
            ident,
            mut generics,
            data,
        } = Simple::from_derive_input(&input)?;
        let g = bounds_g(&generics);
        data_bounds(
            &mut generics,
            &data,
            &g,
            &quote! { ::object_rainbow::Singular },
            &|ix, f| match f.ident.as_ref() {
                Some(ident) => ident == "fetch",
                None => ix == 0,
            },
        );
        generics.make_where_clause().predicates.push(parse_quote! {
            Self: ::std::marker::Sync + ::std::marker::Send
        });
        let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();
        let for_fields = |variant: proc_macro2::TokenStream,
                          fields: &syn::Fields,
                          tail: &proc_macro2::TokenStream| {
            Ok(match fields {
                syn::Fields::Named(_) => quote! {
                    #variant { fetch, .. } => ::object_rainbow::Singular::#tail,
                },
                syn::Fields::Unnamed(_) => quote! {
                    #variant(fetch, ..) => ::object_rainbow::Singular::#tail,
                },
                syn::Fields::Unit => {
                    return Err(syn::Error::new(variant.span(), "nothing to fetch from"));
                }
            })
        };
        let call = |tail| match &data {
            ObjectData::Struct(data) => for_fields(quote! { Self }, &data.fields, &tail),
            ObjectData::Enum(data) => {
                let v = data
                    .variants
                    .iter()
                    .map(|variant| {
                        let vn = &variant.ident;
                        for_fields(quote! { #ident::#vn }, &variant.fields, &tail)
                    })
                    .collect::<syn::Result<Vec<_>>>()?;
                Ok(quote! { #(#v)* })
            }
        };
        let hash = call(quote! { hash(fetch) })?;
        Ok(quote! {
            #[automatically_derived]
            impl #impl_generics ::object_rainbow::Singular for #ident #ty_generics #where_clause {
                fn hash(&'_ self) -> ::object_rainbow::Hash {
                    match self {
                        #hash
                    }
                }
            }
        })
    })
}

#[proc_macro_attribute]
pub fn derive_for_wrapped(args: TokenStream, input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as ItemTrait);
    let sup = if args.is_empty() {
        let sup = input.supertraits.clone();
        quote!(#sup)
    } else {
        args.into()
    };
    let name = input.ident.clone();
    let generics = input.generics.clone();
    let (_, ty_generics, _) = generics.split_for_impl();
    let mut derived = Vec::new();
    for (path, extra) in [
        (
            quote!(extras::mapped::MappedExtra),
            vec![(quote!(__M), quote!(#sup))],
        ),
        (quote!(length_prefixed::Lp), vec![]),
    ] {
        let mut generics = input.generics.clone();
        generics.params.push(parse_quote! {
            __T: #name #ty_generics
        });
        for (i, ty) in &extra {
            generics.params.push(parse_quote! {
                #i: #ty
            });
        }
        let (impl_generics, _, where_clause) = generics.split_for_impl();
        let i = input
            .items
            .clone()
            .into_iter()
            .map(|i| match i {
                TraitItem::Const(i) => ImplItem::Const({
                    let const_token = i.const_token;
                    let ident = i.ident;
                    let colon_token = i.colon_token;
                    let ty = i.ty;
                    let semi_token = i.semi_token;
                    parse_quote! {
                        #const_token
                        #ident
                        #colon_token
                        #ty
                        =
                        <__T as #name #ty_generics>::#ident
                        #semi_token
                    }
                }),
                TraitItem::Fn(i) => ImplItem::Fn({
                    let mut sig = i.sig;
                    let ident = sig.ident.clone();
                    let args = sig
                        .inputs
                        .iter_mut()
                        .enumerate()
                        .map(|(n, i)| match i {
                            FnArg::Receiver(receiver) => {
                                let reference = match &receiver.kind {
                                    syn::ReceiverKind::Reference(a, b, c) => Some(quote!(#a #b #c)),
                                    _ => None,
                                };
                                let mutability = receiver.mutability.as_ref();
                                let ident = &receiver.self_token;
                                quote!(#mutability #reference *#ident)
                            }
                            FnArg::Typed(pat_type) => {
                                let ident = Ident::new(&format!("arg{n}"), pat_type.span());
                                *pat_type.pat = parse_quote!(#ident);
                                quote!(#ident)
                            }
                        })
                        .collect::<Vec<_>>();
                    parse_quote! {
                        #sig
                        {
                            <__T as #name #ty_generics>::#ident(
                                #(#args),*
                            )
                        }
                    }
                }),
                TraitItem::Type(i) => ImplItem::Type({
                    let type_token = i.type_token;
                    let ident = i.ident;
                    let semi_token = i.semi_token;
                    parse_quote! {
                        #type_token
                        #ident
                        =
                        <__T as #name #ty_generics>::#ident
                        #semi_token
                    }
                }),
                _ => unimplemented!("unknown/unsupported item"),
            })
            .collect::<Vec<_>>();
        let extra = extra.into_iter().map(|(k, _)| k);
        derived.push(quote! {
            #[automatically_derived]
            impl #impl_generics #name #ty_generics for ::object_rainbow::#path<
                __T,
                #(#extra),*
            >
            #where_clause
            {
                #(#i)*
            }
        });
    }
    let output = quote! {
        #input

        #(#derived)*
    };
    output.into()
}

#[derive(Debug, FromMeta, Default)]
#[darling(derive_syn_parse)]
struct PodArgs {
    #[darling(default)]
    no_clone: SpannedValue<bool>,
    #[darling(default)]
    no_copy: SpannedValue<bool>,
    #[darling(default)]
    no_default: SpannedValue<bool>,
    #[darling(default)]
    no_size: SpannedValue<bool>,
    #[darling(default)]
    no_niche: SpannedValue<bool>,
    #[darling(default)]
    no_output: SpannedValue<bool>,
    #[darling(default)]
    no_parse: SpannedValue<bool>,
    #[darling(default)]
    no_inline: SpannedValue<bool>,
    #[darling(default)]
    no_inline_output: SpannedValue<bool>,
    #[darling(default)]
    no_ord: SpannedValue<bool>,
    #[darling(default)]
    no_byte_ord: SpannedValue<bool>,
    #[darling(default)]
    no_topology: SpannedValue<bool>,
}

#[proc_macro_attribute]
pub fn pod(args: TokenStream, input: TokenStream) -> TokenStream {
    let (
        PodArgs {
            no_clone,
            no_copy,
            no_default,
            no_size,
            no_niche,
            no_output,
            no_parse,
            no_inline,
            no_inline_output,
            no_ord,
            no_byte_ord,
            no_topology,
        },
        args_error,
    ) = match syn::parse(args) {
        Ok(args) => (args, Default::default()),
        Err(e) => (Default::default(), e.into_compile_error()),
    };
    let thing = proc_macro2::TokenStream::from(input);
    let derive_enum = match syn::parse2::<Item>(thing.clone()) {
        Ok(Item::Struct(_)) => Ok(quote! {}),
        Ok(Item::Enum(_)) => Ok(quote! {
            ::object_rainbow::Enum,
        }),
        Ok(_) => Err(syn::Error::new(thing.span(), "not `struct` or `enum`")),
        Err(e) => Err(e),
    }
    .unwrap_or_else(|e| e.into_compile_error());
    let yes_clone = !no_clone.into_inner();
    let yes_copy = !no_copy.into_inner();
    let derive_clone = if yes_clone {
        quote! {
            ::object_rainbow::XClone,
        }
    } else {
        quote! {}
    };
    let derive_copy = if yes_clone && yes_copy {
        quote! {
            ::object_rainbow::XCopy,
        }
    } else {
        quote! {}
    };
    let derive_default = if no_default.into_inner() {
        quote! {}
    } else {
        quote! {
            ::core::default::Default,
        }
    };
    let yes_output = !no_output.into_inner();
    let yes_parse = !no_parse.into_inner();
    let yes_inline = !no_inline.into_inner();
    let yes_inline_output = !no_inline_output.into_inner();
    let yes_ord = !no_ord.into_inner();
    let yes_byte_ord = !no_byte_ord.into_inner();
    let yes_size = !no_size.into_inner();
    let yes_niche = !no_niche.into_inner();
    let yes_topology = !no_topology.into_inner();
    let derive_to_output = if yes_output {
        quote! {
            ::object_rainbow::ToOutput,
        }
    } else {
        quote! {}
    };
    let derive_inline_output = if yes_output && yes_inline && yes_inline_output {
        quote! {
            ::object_rainbow::InlineOutput,
        }
    } else {
        quote! {}
    };
    let derive_ord = if yes_ord {
        quote! {
            ::core::cmp::PartialOrd,
            ::core::cmp::Ord,
        }
    } else {
        quote! {}
    };
    let derive_byte_ord = if yes_output && yes_ord && yes_byte_ord {
        quote! {
            ::object_rainbow::ByteOrd,
        }
    } else {
        quote! {}
    };
    let derive_parse = if yes_parse {
        quote! {
            ::object_rainbow::Parse,
        }
    } else {
        quote! {}
    };
    let derive_parse_inline = if yes_parse && yes_inline {
        quote! {
            ::object_rainbow::ParseInline,
        }
    } else {
        quote! {}
    };
    let derive_size = if yes_size && yes_output {
        quote! {
            ::object_rainbow::Size,
        }
    } else {
        quote! {}
    };
    let derive_niche = if yes_niche && yes_output {
        quote! {
            ::object_rainbow::MaybeHasNiche,
        }
    } else {
        quote! {}
    };
    let derive_topology = if yes_topology {
        quote! {
            ::object_rainbow::Topological,
        }
    } else {
        quote! {}
    };
    let thing = quote! {
        #args_error
        #[derive(
            #derive_enum
            #derive_clone
            #derive_copy
            ::object_rainbow::XPartialEq,
            ::object_rainbow::XEq,
            #derive_ord
            #derive_default
            ::core::fmt::Debug,
            ::core::hash::Hash,
            #derive_to_output
            #derive_inline_output
            #derive_byte_ord
            ::object_rainbow::ListHashes,
            #derive_topology
            #derive_parse
            #derive_parse_inline
            #derive_size
            #derive_niche
        )]
        #thing
    };
    thing.into()
}
