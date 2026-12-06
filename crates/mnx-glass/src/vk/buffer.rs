// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! MappedBuffer: host-visible coherent buffer, persistently mapped.

use crate::error::{GlassError, GlassResult};
use crate::vk::{memory, GpuCore};
use ash::{vk, Device};

pub struct MappedBuffer {
    pub buffer: vk::Buffer,
    pub memory: vk::DeviceMemory,
    pub size: u64,
    ptr: *mut u8,
}

impl MappedBuffer {
    pub fn new(core: &GpuCore, size: u64, usage: vk::BufferUsageFlags) -> GlassResult<Self> {
        let device = &core.device;
        let info = vk::BufferCreateInfo::default().size(size).usage(usage).sharing_mode(vk::SharingMode::EXCLUSIVE);
        let buffer = unsafe { device.create_buffer(&info, None) }.map_err(GlassError::vk("vkCreateBuffer"))?;
        let reqs = unsafe { device.get_buffer_memory_requirements(buffer) };
        let memory = memory::allocate(
            core,
            reqs,
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
        )?;
        unsafe { device.bind_buffer_memory(buffer, memory, 0) }.map_err(GlassError::vk("vkBindBufferMemory"))?;
        let ptr = unsafe { device.map_memory(memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty()) }
            .map_err(GlassError::vk("vkMapMemory"))? as *mut u8;
        Ok(Self { buffer, memory, size, ptr })
    }

    /// Copies `data` to the start of the buffer; truncates to capacity. Returns elements written.
    pub fn write<T: Copy>(&mut self, data: &[T]) -> usize {
        let elem = std::mem::size_of::<T>().max(1);
        let count = data.len().min(self.size as usize / elem);
        unsafe { std::ptr::copy_nonoverlapping(data.as_ptr() as *const u8, self.ptr, count * elem) };
        count
    }

    /// Copies bytes at `offset`; anything past capacity is dropped.
    pub fn write_at(&mut self, offset: usize, bytes: &[u8]) {
        let end = (offset + bytes.len()).min(self.size as usize);
        if offset < end {
            unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), self.ptr.add(offset), end - offset) };
        }
    }

    /// Mapped contents, for readback after the GPU finished writing.
    pub fn bytes(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.ptr, self.size as usize) }
    }

    pub fn destroy(&mut self, device: &Device) {
        unsafe {
            device.unmap_memory(self.memory);
            device.destroy_buffer(self.buffer, None);
            device.free_memory(self.memory, None);
        }
        self.buffer = vk::Buffer::null();
        self.memory = vk::DeviceMemory::null();
        self.ptr = std::ptr::null_mut();
    }
}
