"""Run inside the snap: the desktop must answer when GLib asks it for the proxy
settings. WebKitGTK asks before every connection, except to this computer, and
gives up without an answer. Needs a session with xdg-desktop-portal."""
import ctypes


class GError(ctypes.Structure):
    _fields_ = [('domain', ctypes.c_uint32), ('code', ctypes.c_int), ('message', ctypes.c_char_p)]


gio = ctypes.CDLL('libgio-2.0.so.0')
gobject = ctypes.CDLL('libgobject-2.0.so.0')
gio.g_proxy_resolver_get_default.restype = ctypes.c_void_p
gio.g_proxy_resolver_lookup.restype = ctypes.POINTER(ctypes.c_char_p)
gio.g_proxy_resolver_lookup.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_void_p, ctypes.c_void_p]
gobject.g_type_name_from_instance.restype = ctypes.c_char_p
gobject.g_type_name_from_instance.argtypes = [ctypes.c_void_p]

resolver = gio.g_proxy_resolver_get_default()
kind = gobject.g_type_name_from_instance(resolver).decode()
assert kind == 'GProxyResolverPortal', f'the desktop is not asked, {kind} is used'
error = ctypes.POINTER(GError)()
proxies = gio.g_proxy_resolver_lookup(resolver, b'https://example.com/', None, ctypes.byref(error))
assert proxies, error.contents.message.decode()
print('PASS: the desktop gives the snap its proxy settings:', proxies[0].decode())
