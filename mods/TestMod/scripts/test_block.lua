function init(ithis)
    events.register_instance(ithis.raw_id, ithis.entity_id, ithis)
    events.on("spawn", ithis.raw_id, function(this, _world, _ecs, _uic, _dt)
        print("Hello from a test block!")
    end)

    events.on("mouse_button_down", ithis.raw_id, function(this, _world, _ecs, _uic, _dt)
        print("Clicked on a test block!")
    end)

    events.on("destroy", ithis.raw_id, function(this, _world, _ecs, _uic, _dt)
        events.unregister_instance(this.raw_id, this.entity_id)
    end)
end
