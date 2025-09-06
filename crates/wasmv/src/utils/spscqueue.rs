use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Single Producer Single Consumer Queue.
pub struct SpscQueue<T, const N: usize> {
    buffer: [UnsafeCell<Option<T>>; N],
    head: AtomicUsize,
    tail: AtomicUsize,
}

unsafe impl<T, const N: usize> Sync for SpscQueue<T, N> {}

impl<T, const N: usize> SpscQueue<T, N> {
    pub fn new() -> Self {
        // `Option<T>`を `None` で初期化
        let buffer: [UnsafeCell<Option<T>>; N] = std::array::from_fn(|_| UnsafeCell::new(None));

        Self {
            buffer,
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }

    pub fn push(&self, value: T) -> bool {
        let head = self.head.load(Ordering::Relaxed);
        let next = (head + 1) % N;

        if next == self.tail.load(Ordering::Acquire) {
            return false; // バッファが満杯
        }

        unsafe { *self.buffer[head].get() = Some(value) };
        self.head.store(next, Ordering::Release);
        true
    }

    pub fn pop(&self) -> Option<T> {
        let tail = self.tail.load(Ordering::Relaxed);
        if tail == self.head.load(Ordering::Acquire) {
            return None; // バッファが空
        }

        let value = unsafe { (*self.buffer[tail].get()).take() }; // `Option<T>` を `take()` で取得
        self.tail.store((tail + 1) % N, Ordering::Release);
        value
    }
}

fn main() {
    use std::sync::Arc;
    use std::thread;

    const SIZE: usize = 15;
    let queue = Arc::new(SpscQueue::<Vec<u8>, SIZE>::new());

    let producer = {
        let queue = Arc::clone(&queue);
        thread::spawn(move || {
            for i in 0..10 {
                let data = vec![i as u8; 10]; // Vec<u8> を作成
                while !queue.push(data.clone()) {} // ループして送信
                println!("Produced {:?}", data);
            }
        })
    };

    let consumer = {
        let queue = Arc::clone(&queue);
        thread::spawn(move || {
            for _ in 0..10 {
                let mut value;
                while {
                    value = queue.pop();
                    value.is_none()
                } {} // 空ならリトライ
                println!("Consumed {:?}", value.unwrap());
            }
        })
    };

    producer.join().unwrap();
    consumer.join().unwrap();
}
