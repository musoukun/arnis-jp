# As and at a car that is not idle. The entity stands 4.51 below the car's floor and looks out of its door.
scoreboard players operation #l_id arnis = @s arnis.lift
scoreboard players operation #l_f arnis = @s arnis.lift_f
execute if score @s arnis.lift_s matches 3 run return run function arnis:lift_jp/move
execute if score @s arnis.lift_s matches 4 run return run function arnis:lift_jp/settle
scoreboard players remove @s arnis.lift_t 1
execute if score @s arnis.lift_s matches 1 if score @s arnis.lift_t matches 80 run function arnis:lift_jp/way_open
execute if score @s arnis.lift_s matches 1 if score @s arnis.lift_t matches ..0 run return run function arnis:lift_jp/close
execute if score @s arnis.lift_s matches 2 if score @s arnis.lift_t matches ..0 run function arnis:lift_jp/next
