#include <assert.h>
#include <string.h>

#include "../../native/hex_usb.c"

// Link only CoreFoundation so every IOKit call resolves to the stubs below.
CFMutableDictionaryRef IOServiceMatching(const char *name)
{
    assert(strcmp(name, "IOUSBHostDevice") == 0);
    return CFDictionaryCreateMutable(NULL, 0, &kCFTypeDictionaryKeyCallBacks,
                                     &kCFTypeDictionaryValueCallBacks);
}

kern_return_t IOServiceGetMatchingServices(mach_port_t port,
                                          CFDictionaryRef matching,
                                          io_iterator_t *iter)
{
    assert(port == MACH_PORT_NULL);
    assert(matching != NULL);
    CFRelease(matching);
    *iter = IO_OBJECT_NULL;
    return KERN_SUCCESS;
}

io_object_t IOIteratorNext(io_iterator_t iter)
{
    (void)iter;
    assert(0 && "an absent iterator must not be advanced");
    return IO_OBJECT_NULL;
}

boolean_t IOIteratorIsValid(io_iterator_t iter)
{
    (void)iter;
    assert(0 && "an absent iterator must not be validated");
    return false;
}

kern_return_t IOObjectRelease(io_object_t object)
{
    (void)object;
    assert(0 && "an absent iterator must not be released");
    return KERN_SUCCESS;
}

IOReturn IOCreatePlugInInterfaceForService(io_service_t service,
                                           CFUUIDRef plugin_type,
                                           CFUUIDRef interface_type,
                                           IOCFPlugInInterface ***plugin,
                                           SInt32 *score)
{
    (void)service;
    (void)plugin_type;
    (void)interface_type;
    (void)plugin;
    (void)score;
    assert(0 && "an absent device has no plugin");
    return kIOReturnNotReady;
}

int main(void)
{
    uint8_t bytes[18] = {0};
    int32_t native_status = 0;
    assert(axlescribe_hex_descriptor(bytes, &native_status) == AX_NOT_FOUND);
    assert(native_status == 0);
    return 0;
}
