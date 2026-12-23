// `migrate!` embute os arquivos no binário; recompila quando eles mudam.
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
