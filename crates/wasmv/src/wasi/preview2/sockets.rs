/*
wit_bindgen::generate!({
    world: "bindings",
    // FIXME: wasi:cli/environment is not implemented yet. suppress errors.
    //  * `with: { "wasi:cli/environment@0.2.3": path::to::bindings, }`
    //  * `with: { "wasi:cli/environment@0.2.3": generate, }`
    generate_all,
});
*/

use super::{bindings::async_io, WasiImpl};
use async_io::wasi::sockets::udp::{self, *};

impl udp::HostOutgoingDatagramStream for WasiImpl {
    fn check_send(
        &mut self,
        self_: wasmtime::component::Resource<OutgoingDatagramStream>,
    ) -> Result<u64, ErrorCode> {
        todo!()
    }

    fn drop(
        &mut self,
        rep: wasmtime::component::Resource<OutgoingDatagramStream>,
    ) -> wasmtime::Result<()> {
        todo!()
    }

    async fn send(
        &mut self,
        self_: wasmtime::component::Resource<OutgoingDatagramStream>,
        datagrams: wasmtime::component::__internal::Vec<OutgoingDatagram>,
    ) -> Result<u64, ErrorCode> {
        todo!()
    }

    fn subscribe(
        &mut self,
        self_: wasmtime::component::Resource<OutgoingDatagramStream>,
    ) -> wasmtime::component::Resource<Pollable> {
        todo!()
    }
}

impl udp::HostIncomingDatagramStream for WasiImpl {
    fn drop(
        &mut self,
        rep: wasmtime::component::Resource<IncomingDatagramStream>,
    ) -> wasmtime::Result<()> {
        todo!()
    }

    fn receive(
        &mut self,
        self_: wasmtime::component::Resource<IncomingDatagramStream>,
        max_results: u64,
    ) -> Result<wasmtime::component::__internal::Vec<IncomingDatagram>, ErrorCode> {
        todo!()
    }

    fn subscribe(
        &mut self,
        self_: wasmtime::component::Resource<IncomingDatagramStream>,
    ) -> wasmtime::component::Resource<Pollable> {
        todo!()
    }
}

impl udp::Host for WasiImpl {}

impl udp::HostUdpSocket for WasiImpl {
    async fn start_bind(
        &mut self,
        self_: wasmtime::component::Resource<UdpSocket>,
        network: wasmtime::component::Resource<Network>,
        local_address: IpSocketAddress,
    ) -> Result<(), ErrorCode> {
        todo!()
    }

    fn finish_bind(
        &mut self,
        self_: wasmtime::component::Resource<UdpSocket>,
    ) -> Result<(), ErrorCode> {
        todo!()
    }

    async fn stream(
        &mut self,
        self_: wasmtime::component::Resource<UdpSocket>,
        remote_address: Option<IpSocketAddress>,
    ) -> Result<
        (
            wasmtime::component::Resource<IncomingDatagramStream>,
            wasmtime::component::Resource<OutgoingDatagramStream>,
        ),
        ErrorCode,
    > {
        todo!()
    }

    fn local_address(
        &mut self,
        self_: wasmtime::component::Resource<UdpSocket>,
    ) -> Result<IpSocketAddress, ErrorCode> {
        todo!()
    }

    fn remote_address(
        &mut self,
        self_: wasmtime::component::Resource<UdpSocket>,
    ) -> Result<IpSocketAddress, ErrorCode> {
        todo!()
    }

    fn address_family(
        &mut self,
        self_: wasmtime::component::Resource<UdpSocket>,
    ) -> IpAddressFamily {
        todo!()
    }

    fn unicast_hop_limit(
        &mut self,
        self_: wasmtime::component::Resource<UdpSocket>,
    ) -> Result<u8, ErrorCode> {
        todo!()
    }

    fn set_unicast_hop_limit(
        &mut self,
        self_: wasmtime::component::Resource<UdpSocket>,
        value: u8,
    ) -> Result<(), ErrorCode> {
        todo!()
    }

    fn receive_buffer_size(
        &mut self,
        self_: wasmtime::component::Resource<UdpSocket>,
    ) -> Result<u64, ErrorCode> {
        todo!()
    }

    fn set_receive_buffer_size(
        &mut self,
        self_: wasmtime::component::Resource<UdpSocket>,
        value: u64,
    ) -> Result<(), ErrorCode> {
        todo!()
    }

    fn send_buffer_size(
        &mut self,
        self_: wasmtime::component::Resource<UdpSocket>,
    ) -> Result<u64, ErrorCode> {
        todo!()
    }

    fn set_send_buffer_size(
        &mut self,
        self_: wasmtime::component::Resource<UdpSocket>,
        value: u64,
    ) -> Result<(), ErrorCode> {
        todo!()
    }

    fn subscribe(
        &mut self,
        self_: wasmtime::component::Resource<UdpSocket>,
    ) -> wasmtime::component::Resource<Pollable> {
        todo!()
    }

    fn drop(&mut self, rep: wasmtime::component::Resource<UdpSocket>) -> wasmtime::Result<()> {
        todo!()
    }
}
