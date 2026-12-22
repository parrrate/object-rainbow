use chacha20poly1305::{XChaCha20Poly1305, aead::Aead};
use object_rainbow::{Object, ToOutput};
use object_rainbow_encrypted::{Key, encrypt_point};
use object_rainbow_fetchall::fetchall;
use object_rainbow_point::{IntoPoint, Point};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Test([u8; 32]);

impl Key for Test {
    type Error = chacha20poly1305::Error;

    fn encrypt(&self, data: &[u8]) -> Vec<u8> {
        println!("encrypt");
        let cipher = {
            use chacha20poly1305::KeyInit;
            XChaCha20Poly1305::new(&self.0.into())
        };
        let nonce = (self.0, data).data_hash();
        let nonce = &nonce.as_slice()[..24];
        let encrypted = cipher
            .encrypt(&nonce.try_into().unwrap(), data)
            .expect("we do not handle encryption errors");
        [nonce, encrypted.as_slice()].concat()
    }

    fn decrypt(&self, data: &[u8]) -> Result<Vec<u8>, Self::Error> {
        let cipher = {
            use chacha20poly1305::KeyInit;
            XChaCha20Poly1305::new(&self.0.into())
        };
        cipher.decrypt(
            &(&data[..24])
                .try_into()
                .map_err(|_| chacha20poly1305::Error)?,
            &data[24..],
        )
    }
}

async fn iterate<T: Object<Extra>, Extra: 'static + Send + Sync + Clone>(
    point: Point<T>,
    extra: Extra,
) -> anyhow::Result<Point<T>> {
    let map = fetchall(&point.fetch().await?).await?;
    let resolve = map.to_resolve();
    Ok(point.with_resolve(resolve, extra))
}

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().init();
    tracing::info!("starting");
    smol::block_on(async move {
        let point = (
            (*b"alisa", *b"feistel").point().point(),
            [1u8, 2, 3, 4].point(),
        )
            .point();
        let key = Test(std::array::from_fn(|i| i as _));
        println!("before encryption 1");
        let point = encrypt_point(key, point).await?;
        println!("after encryption 1");
        let point = iterate(point, key).await?;
        println!("after iterate");
        let point = point.fetch().await?.into_inner().point();
        println!("before encryption 2");
        let point = encrypt_point(key, point).await?;
        println!("after encryption 2");
        let point = point.fetch().await?.into_inner().point();
        assert_eq!(
            point.fetch().await?.0.fetch().await?.fetch().await?.0,
            *b"alisa",
        );
        assert_eq!(
            point.fetch().await?.0.fetch().await?.fetch().await?.1,
            *b"feistel",
        );
        println!("all right");
        Ok(())
    })
}
