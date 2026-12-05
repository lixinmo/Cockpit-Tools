//! A remote H2 NACK exercises the upload wrapper's explicit replay path.
use super::{protocol_nack, Deadline, Opening, MIN_BYTES};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use std::time::Duration;
use tokio::{net::TcpListener, task::JoinSet, time::Instant};

#[tokio::test]
async fn upload_nack_protected_chatgpt_post_stops_at_first_dispatch() {
    let certificate = rcgen::generate_simple_self_signed(vec!["chatgpt.com".into()]).unwrap();
    let root = reqwest::Certificate::from_der(certificate.cert.der()).unwrap();
    let key = rustls::pki_types::PrivatePkcs8KeyDer::from(certificate.key_pair.serialize_der());
    let mut tls = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_no_client_auth()
    .with_single_cert(vec![certificate.cert.der().clone()], key.into())
    .unwrap();
    tls.alpn_protocols = vec![b"h2".to_vec()];
    let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(tls));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let received = Arc::new(AtomicUsize::new(0));
    let requests = received.clone();
    let server = tokio::spawn(async move {
        let mut connections = JoinSet::new();
        loop {
            let (socket, _) = listener.accept().await.unwrap();
            let acceptor = acceptor.clone();
            let requests = requests.clone();
            connections.spawn(async move {
                let tls = acceptor.accept(socket).await.unwrap();
                let mut connection = h2::server::handshake(tls).await.unwrap();
                while let Some(Ok((_request, mut response))) = connection.accept().await {
                    requests.fetch_add(1, Ordering::SeqCst);
                    response.send_reset(h2::Reason::REFUSED_STREAM);
                }
            });
        }
    });

    for (protected, expected) in [(true, 1), (false, 3)] {
        let builder = reqwest::Client::builder()
            .no_proxy()
            .use_rustls_tls()
            .tls_built_in_root_certs(false)
            .add_root_certificate(root.clone())
            .resolve("chatgpt.com", addr);
        let client = if protected {
            builder.cockpit_connect_retry(|_| false)
        } else {
            builder
        };
        let client = client.build().unwrap();
        let request = client
            .post(format!("https://chatgpt.com:{}/responses", addr.port()))
            .body(vec![b'x'; MIN_BYTES])
            .build()
            .unwrap();
        let opening = Opening::new(
            Instant::now() + Duration::from_secs(8),
            Deadline::NONE,
            Duration::ZERO,
        );
        let before = received.load(Ordering::SeqCst);
        let error = opening
            .run(opening.execute(&client, request))
            .await
            .unwrap()
            .unwrap_err();
        assert!(protocol_nack(&error), "{error:?}");
        assert_eq!(received.load(Ordering::SeqCst) - before, expected);
    }
    server.abort();
}
