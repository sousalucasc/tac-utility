fn main() {
    let dir = "../../../firmware/nucleo";
    println!("cargo:rerun-if-changed={dir}");
    cc::Build::new()
        .files([format!("{dir}/tecla.c"), format!("{dir}/pc.c")])
        .std("c11")
        .flag_if_supported("/utf-8")
        .warnings(true)
        .extra_warnings(true)
        .warnings_into_errors(true)
        .compile("nucleo");
}
