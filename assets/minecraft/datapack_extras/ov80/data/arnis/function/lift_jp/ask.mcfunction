# As the car. Asked for the floor it stands at: the doors open again. Otherwise the floor joins the list.
execute if score @s arnis.lift_s matches 3.. if score #l_f arnis matches 0 run return 0
execute unless score @s arnis.lift_s matches 3.. if score #l_f arnis matches 0 run return run function arnis:lift_jp/open
execute unless score @s arnis.lift_s matches 3.. if score #l_f arnis = @s arnis.lift_f run return run function arnis:lift_jp/open
execute as @e[type=marker,tag=arnis.lift_floor] if score @s arnis.lift = #l_id arnis if score @s arnis.lift_f = #l_f arnis run scoreboard players set @s arnis.lift_q 1
function arnis:lift_jp/lamps
# Waiting with the doors shut: off it goes.
execute if score @s arnis.lift_s matches 0 run scoreboard players set @s arnis.lift_t 1
execute if score @s arnis.lift_s matches 0 run scoreboard players set @s arnis.lift_s 2
# Standing with the doors open: do not keep them waiting.
execute if score @s arnis.lift_s matches 1 if score @s arnis.lift_t matches 31.. run scoreboard players set @s arnis.lift_t 30
