local min = math.min
local max = math.max

function init(ithis)
    events.register_instance(ithis.raw_id, ithis.entity_id, ithis)
    events.on("update", ithis.raw_id, function(this, world, _ecs, _uic, dt)
        local imbalance = api.get_imbalance(world, this.net_id)
        if imbalance then
            this.stored = min(this.capacity, max(this.stored + imbalance * dt, 0))
        end
    end)

    events.on("mouse_button_down", ithis.raw_id, function(this, _world, _ecs, _uic, _dt)
        print(this.stored)
    end)

    events.on("destroy", ithis.raw_id, function(this, _world, _ecs, _uic, _dt)
        events.unregister_instance(this.raw_id, this.entity_id)
    end)
end
