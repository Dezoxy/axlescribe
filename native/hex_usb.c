#include <CoreFoundation/CoreFoundation.h>
#include <IOKit/IOCFPlugIn.h>
#include <IOKit/IOKitLib.h>
#include <IOKit/usb/IOUSBLib.h>
#include <stdint.h>

enum ax_descriptor_status {
    AX_OK,
    AX_NOT_FOUND,
    AX_AMBIGUOUS,
    AX_OS_ERROR,
    AX_INVALID,
};

static int32_t os_error(int32_t *native_status, int32_t code)
{
    *native_status = code;
    return AX_OS_ERROR;
}

static int32_t read_descriptor(io_service_t service, uint8_t bytes[18],
                               int32_t *native_status)
{
    IOCFPlugInInterface **plugin = NULL;
    IOUSBDeviceInterface182 **device = NULL;
    SInt32 score = 0;
    IOReturn status = IOCreatePlugInInterfaceForService(
        service, kIOUSBDeviceUserClientTypeID, kIOCFPlugInInterfaceID,
        &plugin, &score);
    if (status != kIOReturnSuccess || !plugin) {
        if (plugin) (*plugin)->Release(plugin);
        return os_error(native_status, status ? status : kIOReturnInternalError);
    }

    HRESULT query = (*plugin)->QueryInterface(
        plugin, CFUUIDGetUUIDBytes(kIOUSBDeviceInterfaceID182), (LPVOID *)&device);
    (*plugin)->Release(plugin);
    if (query != S_OK || !device) {
        if (device) (*device)->Release(device);
        return os_error(native_status, query ? query : kIOReturnInternalError);
    }

    // The device recipient and standard IN request limit this to the device descriptor.
    IOUSBDevRequestTO request = {
        .bmRequestType = 0x80,
        .bRequest = kUSBRqGetDescriptor,
        .wValue = kUSBDeviceDesc << 8,
        .wLength = 18,
        .pData = bytes,
        .noDataTimeout = 1000,
        .completionTimeout = 1500,
    };
    status = (*device)->DeviceRequestTO(device, &request);
    (*device)->Release(device);
    if (status != kIOReturnSuccess) return os_error(native_status, status);
    if (request.wLenDone != 18) return AX_INVALID;
    return AX_OK;
}

int32_t axlescribe_hex_descriptor(uint8_t bytes[18], int32_t *native_status)
{
    CFMutableDictionaryRef match = IOServiceMatching("IOUSBHostDevice");
    if (!match) return os_error(native_status, kIOReturnNoMemory);

    const int vid = 0x0483, pid = 0xa0cb;
    CFNumberRef vendor = CFNumberCreate(NULL, kCFNumberIntType, &vid);
    CFNumberRef product = CFNumberCreate(NULL, kCFNumberIntType, &pid);
    if (!vendor || !product) {
        if (vendor) CFRelease(vendor);
        if (product) CFRelease(product);
        CFRelease(match);
        return os_error(native_status, kIOReturnNoMemory);
    }
    CFDictionarySetValue(match, CFSTR("idVendor"), vendor);
    CFDictionarySetValue(match, CFSTR("idProduct"), product);
    CFRelease(vendor);
    CFRelease(product);

    io_iterator_t iter = IO_OBJECT_NULL;
    IOReturn status = IOServiceGetMatchingServices(MACH_PORT_NULL, match, &iter);
    if (status != kIOReturnSuccess) return os_error(native_status, status);
    if (iter == IO_OBJECT_NULL) return AX_NOT_FOUND;

    io_service_t first = IOIteratorNext(iter);
    io_service_t other = IOIteratorNext(iter);
    Boolean valid = IOIteratorIsValid(iter);
    IOObjectRelease(iter);

    int32_t result;
    if (other) result = AX_AMBIGUOUS;
    else if (!valid) result = os_error(native_status, kIOReturnNotReady);
    else if (!first) result = AX_NOT_FOUND;
    else result = read_descriptor(first, bytes, native_status);

    if (other) IOObjectRelease(other);
    if (first) IOObjectRelease(first);
    return result;
}
