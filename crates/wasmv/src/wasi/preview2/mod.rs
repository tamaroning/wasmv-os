use bindings::async_io::Command;

pub mod bindings;
pub mod sockets;

struct WasiImpl;

pub fn add_to_linker<T>(linker: &mut wasmtime::component::Linker<T>) {
    /*
    let mut i = WasiImpl;
    let c = |t: &mut T| { &mut i };

    bindings::async_io::wasi::sockets::udp::add_to_linker(linker, c);
    */
}

pub async fn cli_run<T: Send>(
    store: impl wasmtime::AsContextMut<Data = T>,
    component: &wasmtime::component::Component,
    linker: &wasmtime::component::Linker<T>,
) -> () {
    let command = bindings::async_io::Command::instantiate_async(store, component, linker).await.unwrap();
    let guest = command.wasi_cli_run();
    guest.call_run(&mut store).await;
}
