scoreboard players remove @s arnis.lift_t 1
scoreboard players operation #l_goal arnis = @s arnis.lift_y
scoreboard players operation #l_y arnis = #l_goal arnis
scoreboard players set #l_left arnis 0
execute if score @s arnis.lift_t matches ..0 run return run function arnis:lift_jp/arrive
execute if score @s arnis.lift_d matches 1 run function arnis:lift_jp/lift
execute if score @s arnis.lift_d matches -1 run function arnis:lift_jp/heavy
