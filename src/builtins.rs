use quote::quote;

use crate::{ast::VarType, tast::BuiltinFunction};

pub fn real_of_int() -> BuiltinFunction {
    BuiltinFunction::new(
        "real_of_int".into(),
        [VarType::Int].into(),
        VarType::Float.into(),
        |args| match args {
            [arg] => quote! { (#arg) as f64 },
            _ => unreachable!(),
        },
    )
}

pub fn int_of_real() -> BuiltinFunction {
    BuiltinFunction::new(
        "int_of_real".into(),
        [VarType::Float].into(),
        VarType::Int.into(),
        |args| match args {
            [arg] => quote! { (#arg) as i64 },
            _ => unreachable!(),
        },
    )
}
