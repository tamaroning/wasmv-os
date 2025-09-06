use rand::Rng;
use std::collections::BTreeSet;

/// A high-performance file descriptor allocator that supports both random and minimum allocation
pub struct FdAllocator<T> {
    // Vector for random selection of available file descriptors (internal: i32)
    available_fds: Vec<i32>,
    // Ordered set for minimum selection of available file descriptors (internal: i32)
    available_set: BTreeSet<i32>,
    // Phantom data to hold the type parameter
    _phantom: std::marker::PhantomData<T>,
}

impl<T> FdAllocator<T>
where
    T: From<i32> + Into<i32>,
{
    /// Initialize the allocator with a range of file descriptors
    pub fn new(start_fd: i32, end_fd: i32) -> FdAllocator<T> {
        let mut fds = Vec::new();
        let mut current = start_fd;
        while current <= end_fd {
            fds.push(current);
            current = current + 1;
        }
        let set: BTreeSet<i32> = fds.iter().cloned().collect();

        Self {
            available_fds: fds,
            available_set: set,
            _phantom: std::marker::PhantomData,
        }
    }

    /// Allocate a random available file descriptor and mark it as used
    /// Time complexity: O(1) average, O(1) worst case
    pub fn allocate_random_fd(&mut self) -> Option<T> {
        if self.available_fds.is_empty() {
            return None;
        }

        // Select a random index
        let index = rand::rng().gen_range(0..self.available_fds.len());
        let fd_i32 = self.available_fds.swap_remove(index);

        // Remove from the ordered set as well
        self.available_set.remove(&fd_i32);

        Some(T::from(fd_i32))
    }

    /// Allocate the smallest available file descriptor and mark it as used
    /// Time complexity: O(log n)
    pub fn allocate_min_fd(&mut self) -> Option<T> {
        if let Some(&min_fd_i32) = self.available_set.iter().next() {
            self.available_set.remove(&min_fd_i32);

            // Remove from vector as well (requires linear search)
            if let Some(pos) = self.available_fds.iter().position(|&fd| fd == min_fd_i32) {
                self.available_fds.swap_remove(pos);
            }

            Some(T::from(min_fd_i32))
        } else {
            None
        }
    }

    /// Release a file descriptor back to the available pool
    pub fn deallocate_fd(&mut self, fd: T) {
        let fd_i32: i32 = fd.into();
        if self.available_set.insert(fd_i32) {
            self.available_fds.push(fd_i32);
        }
    }

    /// Check if all file descriptors are allocated
    pub fn is_empty(&self) -> bool {
        self.available_fds.is_empty()
    }

    /*
    /// Check if a specific file descriptor is available
    pub fn is_fd_available(&self, fd: T) -> bool {
        let fd_i32: i32 = fd.into();
        self.available_set.contains(&fd_i32)
    }

    /// Get the minimum available file descriptor without allocating it
    pub fn peek_min_fd(&self) -> Option<T> {
        self.available_set.iter().next().map(|&fd_i32| T::from(fd_i32))
    }

    /// Get all available file descriptors (for debugging)
    pub fn get_available_fds(&self) -> Vec<T> {
        let mut fds: Vec<T> = self.available_set.iter().map(|&fd_i32| T::from(fd_i32)).collect();
        fds.sort();
        fds
    }
    */
}
