use proc_macro::TokenStream;
use quote::quote;
use syn::{
    parse_macro_input, Attribute, Data, DataStruct, DeriveInput, Field, Fields, FieldsNamed, Ident,
    LitStr, Type,
};

fn parse_column_or_table_name(attributes: &[Attribute], table_or_column: &str) -> Option<String> {
    if attributes.is_empty() {
        return None;
    }
    if !attributes[0].path.is_ident(table_or_column) {
        return None;
    }
    let res: Result<LitStr, _> = attributes[0].parse_args();
    if res.is_err() {
        return None;
    }
    Some(res.unwrap().value())
}

fn get_fields(data: Data) -> (Option<Vec<Field>>, bool) {
    let structure: Option<DataStruct> = match data {
        syn::Data::Struct(struct_) => Some(struct_),
        _ => None,
    };

    let mut table_is_empty = false;
    let fields_opt = match structure {
        Some(struct_) => match struct_.fields {
            Fields::Named(FieldsNamed { named, .. }) => {
                Some(named.into_iter().collect::<Vec<Field>>())
            }
            Fields::Unit => {
                table_is_empty = true;
                None
            }
            _ => None,
        },
        _ => None,
    };
    (fields_opt, table_is_empty)
}

#[proc_macro_derive(Object, attributes(table_name, column_name))]
pub fn derive_object(input: TokenStream) -> TokenStream {
    let DeriveInput {
        ident, data, attrs, ..
    } = parse_macro_input!(input);

    let table_name = match parse_column_or_table_name(&attrs, "table_name") {
        Some(name) => name,
        None => ident.to_string(),
    };

    let (fields_vec_opt, table_is_empty) = get_fields(data);
    if fields_vec_opt.is_none() && !table_is_empty {
        panic!("Something went wrong in #Derive(Object)");
    }
    let mut fields_names = Vec::<Ident>::new();
    let mut column_names = Vec::<String>::new();
    let mut types_names = Vec::<Type>::new();
    if !table_is_empty {
        for field in fields_vec_opt.unwrap() {
            types_names.push(field.ty);
            column_names.push(
                match parse_column_or_table_name(&field.attrs, "column_name") {
                    Some(x) => x,
                    None => field.ident.as_ref().unwrap().to_string(),
                },
            );
            fields_names.push(field.ident.unwrap());
        }
    }

    let quote = quote! {
        impl ::orm::Object for #ident {
            const SCHEMA: &'static ::orm::object::Schema = &::orm::object::Schema {
                table_name: #table_name,
                type_name: stringify!(#ident),
                attrs: &[#(::orm::object::Attribute {
                    name: stringify!(#fields_names),
                    data_type: <#types_names as ::orm::data::AsDataType>::DATA_TYPE,
                    column_name: #column_names,
                    },)*],
            };

            fn as_table_row(&self) -> ::orm::storage::Row {
                let values = vec![#((&self.#fields_names).into()), *];
                let mut row: ::orm::storage::Row = Vec::new();
                for name in values {
                    row.push(name);
                }
                row
            }

            fn from_table_row(row: ::orm::storage::Row) -> Self {
                let mut iter = row.into_iter();
                Self { #(#fields_names: ::std::convert::From::from(iter.next().unwrap())), *}
            }
        }
    };
    quote.into()
}
