use super::{NaturalSortKind, natural_sort_target};
use crate::{ClassDeclaration, FieldDeclaration, Function, IrType, Module, ValueId};

fn vector_module(class_name: &str, leaves: Vec<IrType>) -> Module {
    let fields = leaves
        .into_iter()
        .enumerate()
        .map(|(index, field_type)| FieldDeclaration {
            name: format!("$leaf{index}"),
            field_type,
        })
        .collect();
    let mut module = Module::new("sort_test".to_owned(), "standard".to_owned());
    module.classes.push(ClassDeclaration {
        name: class_name.to_owned(),
        superclass: None,
        fields,
        methods: Vec::new(),
        dense_integers: false,
    });
    module
}

fn sort_function(name: &str, class_name: &str, extra_parameter: bool) -> Function {
    let mut function = Function::new(name.to_owned(), IrType::Unit);
    function
        .parameters
        .push((ValueId(0), IrType::Object(class_name.to_owned())));
    if extra_parameter {
        function.parameters.push((ValueId(1), IrType::I64));
    }
    function
}

#[test]
fn recognizes_natural_vector_sorts_and_rejects_comparators_and_records() {
    let module = vector_module("$vector<integer>", vec![IrType::I64]);
    let natural = sort_function("@__collection.0.Sort", "$vector<integer>", false);
    assert_eq!(
        natural_sort_target(&natural, &module),
        Some(NaturalSortKind::Integer)
    );
    let suffixed = sort_function("@__collection.0.Sort.1", "$vector<integer>", false);
    assert_eq!(natural_sort_target(&suffixed, &module), None);
    let two_parameters = sort_function("@__collection.0.Sort", "$vector<integer>", true);
    assert_eq!(natural_sort_target(&two_parameters, &module), None);
    let record_module = vector_module("$vector<pair>", vec![IrType::I64, IrType::I64]);
    let record_sort = sort_function("@__collection.0.Sort", "$vector<pair>", false);
    assert_eq!(natural_sort_target(&record_sort, &record_module), None);
}
