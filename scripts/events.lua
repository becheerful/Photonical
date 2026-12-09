local __handler = {}
local __instances = {}

events = {}

function __dispatch(event, maybe_listener_type, maybe_id, ...)
    local e = __handler[event]
    if not e then return end

    if maybe_listener_type and maybe_id then
        if e[maybe_listener_type] then
            local listener = __instances[maybe_listener_type]
            if listener and listener[maybe_id] then
                e[maybe_listener_type](listener[maybe_id], ...)
            end
        end
        return
    end

    for listener_type, fn in pairs(e) do
        for _, this in pairs(__instances[listener_type] or {}) do
            fn(this, ...)
        end
    end
end

function events.register_instance(listener_type, id, this)
    __instances[listener_type] = __instances[listener_type] or {}
    __instances[listener_type][id] = this
end

function events.unregister_instance(listener_type, id)
    if __instances[listener_type] then
        __instances[listener_type][id] = nil
    end
end

function events.on(event, listener_type, fn)
    __handler[event] = __handler[event] or {}
    __handler[event][listener_type] = __handler[event][listener_type] or nil
    __handler[event][listener_type] = fn
end

function events.clear(listener_type)
    for _, e in pairs(__handler) do
        e[listener_type] = nil
    end

    __instances[listener_type] = nil
end
