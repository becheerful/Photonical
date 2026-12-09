function init(ithis)
    events.register_instance(ithis.raw_id, ithis.entity_id, ithis)
    events.on("update", ithis.raw_id, function(this, world, ecs, _uic, dt)
        if api.get_str_id(
                api.get_raw_id(ecs, api.get_tile_uid_at(world, this.pos[1], this.pos[2]))
            ) ~= this.source then
            return
        end

        this.timer = this.timer + dt
        if this.timer >= this.working_time then
            this.timer = 0
            this.stored = this.stored + 1
        end
    end)

    events.on("mouse_button_down", ithis.raw_id, function(this, _world, _ecs, _uic, _dt)
        print("Stored: " .. this.stored)
    end)

    events.on("destroy", ithis.raw_id, function(this, id, _world, _ecs, _uic, _dt)
        events.unregister_instance(this.raw_id, this.entity_id)
    end)
end
