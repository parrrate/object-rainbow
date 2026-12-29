use syn::{DataEnum, DataStruct, Error};

pub(crate) enum ObjectData {
    Struct(DataStruct),
    Enum(DataEnum),
}

impl TryFrom<&syn::Data> for ObjectData {
    type Error = darling::Error;

    fn try_from(data: &syn::Data) -> Result<Self, Self::Error> {
        match data {
            syn::Data::Struct(data) => Ok(Self::Struct(data.clone())),
            syn::Data::Enum(data) => Ok(Self::Enum(data.clone())),
            syn::Data::Union(data) => {
                Err(Error::new_spanned(data.union_token, "`union`s are not supported").into())
            }
        }
    }
}
